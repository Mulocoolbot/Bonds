use laravel::prelude::*;

pub const INTENDED_URL_KEY: &str = "intended_url";

pub fn sanitize_intended_url(candidate: Option<&str>) -> Option<String> {
    let trimmed = candidate?.trim();

    if trimmed.is_empty()
        || !trimmed.starts_with('/')
        || trimmed.starts_with("//")
        || trimmed.starts_with("/\\")
        || trimmed.contains(['\r', '\n', '\0'])
    {
        return None;
    }

    let path_part = trimmed.split(['?', '#']).next().unwrap_or(trimmed);
    if path_part.contains("://") {
        return None;
    }

    Some(trimmed.to_owned())
}

pub fn remember_intended_url(session: &Session, candidate: Option<&str>) {
    if let Some(path) = sanitize_intended_url(candidate) {
        session.put(INTENDED_URL_KEY, path);
    }
}

pub fn pull_intended_url(session: &Session) -> Option<String> {
    let stored = session.pull::<String>(INTENDED_URL_KEY);
    sanitize_intended_url(stored.as_deref())
}
