export interface Env {
  BONDS_WEBHOOK_URL: string;
  SUPERBANK_WEBHOOK_SECRET: string;
}

interface ParsedBody {
  text: string;
  html: string;
}

interface InboundPayload {
  sender: string;
  subject: string;
  headers: Record<string, string>;
  body: string;
  html_body: string | null;
  spf: string | null;
  dkim: string | null;
  dkim_domain: string | null;
}

const CAPTURED_HEADERS = [
  "authentication-results",
  "arc-authentication-results",
  "dkim-signature",
  "received-spf",
  "message-id",
  "date",
  "from",
  "reply-to",
];

export default {
  async email(message: ForwardableEmailMessage, env: Env): Promise<void> {
    const rawEmail = await new Response(message.raw).text();
    const { text, html } = extractMimeBodies(rawEmail);

    const headers: Record<string, string> = {};
    for (const name of CAPTURED_HEADERS) {
      const value = message.headers.get(name);
      if (value) {
        headers[name] = value;
      }
    }

    const authResults =
      headers["authentication-results"] ?? headers["arc-authentication-results"] ?? "";
    const dkimSig = headers["dkim-signature"] ?? "";

    const payload: InboundPayload = {
      sender: message.headers.get("from") ?? message.from,
      subject: message.headers.get("subject") ?? "",
      headers,
      body: text,
      html_body: html || null,
      spf: extractAuthStatus(authResults, "spf"),
      dkim: extractAuthStatus(authResults, "dkim"),
      dkim_domain: extractDkimDomain(authResults, dkimSig),
    };

    const rawBody = JSON.stringify(payload);
    const timestamp = Math.floor(Date.now() / 1000).toString();
    const signature = await signPayload(env.SUPERBANK_WEBHOOK_SECRET, timestamp, rawBody);

    const response = await fetch(env.BONDS_WEBHOOK_URL, {
      method: "POST",
      headers: {
        "content-type": "application/json",
        "x-bonds-timestamp": timestamp,
        "x-bonds-signature": signature,
      },
      body: rawBody,
    });

    if (!response.ok) {
      const errText = await response.text();
      throw new Error(`Bonds webhook returned ${response.status}: ${errText}`);
    }
  },
};

// Sign "{timestamp}.{rawBody}" with HMAC-SHA256 to match Bonds backend verification.
async function signPayload(secret: string, timestamp: string, rawBody: string): Promise<string> {
  const encoder = new TextEncoder();
  const key = await crypto.subtle.importKey(
    "raw",
    encoder.encode(secret),
    { name: "HMAC", hash: "SHA-256" },
    false,
    ["sign"],
  );
  const digest = await crypto.subtle.sign("HMAC", key, encoder.encode(`${timestamp}.${rawBody}`));
  const bytes = new Uint8Array(digest);
  let hex = "";
  for (const byte of bytes) {
    hex += byte.toString(16).padStart(2, "0");
  }
  return `sha256=${hex}`;
}

function extractAuthStatus(authResults: string, mechanism: "spf" | "dkim"): string | null {
  const match = authResults.match(new RegExp(`${mechanism}=(pass|fail|softfail|neutral|none)`, "i"));
  return match ? match[1].toLowerCase() : null;
}

function extractDkimDomain(authResults: string, dkimSig: string): string | null {
  const fromHeader = authResults.match(/header\.d=([A-Za-z0-9.-]+)/i);
  if (fromHeader) {
    return fromHeader[1].toLowerCase();
  }
  const fromSig = dkimSig.match(/\bd=([A-Za-z0-9.-]+)/i);
  return fromSig ? fromSig[1].toLowerCase() : null;
}

function extractMimeBodies(raw: string): ParsedBody {
  const splitIdx = raw.search(/\r?\n\r?\n/);
  if (splitIdx === -1) {
    return { text: raw, html: "" };
  }

  const headerBlock = raw.slice(0, splitIdx);
  const bodyBlock = raw.slice(splitIdx).replace(/^\r?\n\r?\n/, "");
  const boundaryMatch = headerBlock.match(/boundary=(?:"([^"]+)"|([^\s;]+))/i);

  if (!boundaryMatch) {
    const contentType = getHeader(headerBlock, "content-type").toLowerCase();
    const encoding = getHeader(headerBlock, "content-transfer-encoding").toLowerCase();
    const decoded = decodeTransferEncoding(bodyBlock, encoding);
    return contentType.includes("text/html")
      ? { text: "", html: decoded }
      : { text: decoded, html: "" };
  }

  const boundary = boundaryMatch[1] ?? boundaryMatch[2];
  const parts = bodyBlock.split(`--${boundary}`);
  let text = "";
  let html = "";

  for (const part of parts) {
    const trimmed = part.trim();
    if (!trimmed || trimmed === "--") {
      continue;
    }
    const nested = extractMimeBodies(trimmed);
    if (!text && nested.text) {
      text = nested.text;
    }
    if (!html && nested.html) {
      html = nested.html;
    }
  }

  return { text, html };
}

function getHeader(headerBlock: string, name: string): string {
  const unfolded = headerBlock.replace(/\r?\n[ \t]+/g, " ");
  const match = unfolded.match(new RegExp(`^${name}:\\s*(.*)$`, "im"));
  return match ? match[1].trim() : "";
}

function decodeTransferEncoding(body: string, encoding: string): string {
  if (encoding.includes("base64")) {
    try {
      const compact = body.replace(/\s+/g, "");
      const binary = atob(compact);
      const bytes = Uint8Array.from(binary, (c) => c.charCodeAt(0));
      return new TextDecoder("utf-8").decode(bytes);
    } catch {
      return body;
    }
  }

  if (encoding.includes("quoted-printable")) {
    return body
      .replace(/=\r?\n/g, "")
      .replace(/=([0-9A-Fa-f]{2})/g, (_, hex: string) =>
        String.fromCharCode(parseInt(hex, 16)),
      );
  }

  return body;
}
