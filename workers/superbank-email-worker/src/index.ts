export interface Env {
  BONDS_WEBHOOK_URL: string;
  SUPERBANK_WEBHOOK_SECRET: string;
}

export interface ParsedBody {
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
  "subject",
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
      body: text.trim(),
      html_body: html.trim() || null,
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

export function extractAuthStatus(authResults: string, mechanism: "spf" | "dkim"): string | null {
  const match = authResults.match(
    new RegExp(`\\b${mechanism}=(pass|fail|softfail|neutral|none|permerror|temperror)\\b`, "i"),
  );
  return match ? match[1].toLowerCase() : null;
}

export function extractDkimDomain(authResults: string, dkimSig: string): string | null {
  const candidates: string[] = [];
  for (const clause of authResults.split(";")) {
    if (!/\bdkim=pass\b/i.test(clause)) {
      continue;
    }
    for (const match of clause.matchAll(/\bheader\.(?:d|i)=([^\s;()]+)/gi)) {
      const domain = normalizeDomain(match[1]);
      if (domain) {
        candidates.push(domain);
      }
    }
  }

  const superbank = candidates.find((d) => d === "superbank.id" || d.endsWith(".superbank.id"));
  if (superbank) {
    return superbank;
  }
  if (candidates.length > 0) {
    return candidates[0];
  }

  const fromSig = dkimSig.match(/\bd=([A-Za-z0-9.-]+)/i);
  return fromSig ? normalizeDomain(fromSig[1]) : null;
}

function normalizeDomain(raw: string): string {
  const cleaned = raw.trim().replace(/\.+$/, "");
  const parts = cleaned.split("@");
  return (parts[parts.length - 1] ?? "").replace(/\.+$/, "").toLowerCase();
}

// Production Superbank emails leave text/plain empty and put base64/QP HTML inside text/html.
export function extractMimeBodies(raw: string): ParsedBody {
  const splitIdx = raw.search(/\r?\n\r?\n/);
  if (splitIdx === -1) {
    return { text: raw, html: "" };
  }

  const headerBlock = raw.slice(0, splitIdx);
  const bodyBlock = raw.slice(splitIdx).replace(/^\r?\n\r?\n/, "");
  const rawContentType = getHeader(headerBlock, "content-type");
  const contentType = rawContentType.toLowerCase();
  const boundaryMatch = rawContentType.match(/boundary=(?:"([^"]+)"|([^\s;]+))/i);

  if (!boundaryMatch) {
    const encoding = getHeader(headerBlock, "content-transfer-encoding").toLowerCase();
    const decoded = decodeTransferEncoding(bodyBlock, encoding);
    if (contentType.includes("text/html")) {
      return { text: "", html: decoded };
    }
    if (!contentType || contentType.includes("text/plain")) {
      return { text: decoded, html: "" };
    }
    return { text: "", html: "" };
  }

  const boundary = boundaryMatch[1] ?? boundaryMatch[2];
  const parts = bodyBlock.split(`--${boundary}`).slice(1);
  let text = "";
  let html = "";

  for (const part of parts) {
    if (part.startsWith("--")) {
      break;
    }
    const trimmed = part.replace(/^\r?\n/, "").replace(/\r?\n$/, "");
    if (!trimmed) {
      continue;
    }
    const nested = extractMimeBodies(trimmed);
    if (!text && nested.text.trim()) {
      text = nested.text;
    }
    if (!html && nested.html.trim()) {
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

export function decodeTransferEncoding(body: string, encoding: string): string {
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
    const unfolded = body.replace(/=\r?\n/g, "");
    const bytes: number[] = [];
    const encoder = new TextEncoder();

    for (let i = 0; i < unfolded.length; i++) {
      if (unfolded[i] === "=" && /^[0-9A-Fa-f]{2}$/.test(unfolded.slice(i + 1, i + 3))) {
        bytes.push(parseInt(unfolded.slice(i + 1, i + 3), 16));
        i += 2;
      } else {
        for (const byte of encoder.encode(unfolded[i])) {
          bytes.push(byte);
        }
      }
    }

    return new TextDecoder("utf-8").decode(new Uint8Array(bytes));
  }

  return body;
}
