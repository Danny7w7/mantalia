-- Credenciales de API (claves Bearer) y registro de idempotencia para /api/v1/*.
-- El secreto nunca se guarda en claro: solo su hash SHA-256 y un prefijo visible.

CREATE FUNCTION app_api_key_hash() RETURNS bytea LANGUAGE sql STABLE AS $$
  SELECT decode(NULLIF(current_setting('app.api_key_hash', true), ''), 'hex')
$$;

CREATE TABLE api_keys (
    id           uuid PRIMARY KEY,
    account_id   uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    member_id    uuid NOT NULL REFERENCES members ON DELETE CASCADE,
    user_id      uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    name         text NOT NULL,
    prefix       text NOT NULL,
    token_hash   bytea NOT NULL UNIQUE,
    active       boolean NOT NULL DEFAULT true,
    last_used_at timestamptz,
    expires_at   timestamptz,
    created_by   uuid REFERENCES members ON DELETE SET NULL,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX api_keys_account_idx ON api_keys (account_id, created_at DESC);
CREATE INDEX api_keys_member_idx ON api_keys (member_id);

-- Solo audita creación, borrado y cambios de configuración (no last_used_at).
CREATE TRIGGER audit_api_keys
    AFTER INSERT OR DELETE OR UPDATE OF name, active, expires_at ON api_keys
    FOR EACH ROW EXECUTE FUNCTION audit_row();

ALTER TABLE api_keys ENABLE ROW LEVEL SECURITY;
ALTER TABLE api_keys FORCE ROW LEVEL SECURITY;
CREATE POLICY api_keys_access ON api_keys
    USING (account_id = app_account_id() OR token_hash = app_api_key_hash())
    WITH CHECK (account_id = app_account_id());

-- Registro de claves de idempotencia (Idempotency-Key) para reintentos seguros en POST.
CREATE TABLE api_idempotency (
    account_id    uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    key           uuid NOT NULL,
    method        text NOT NULL,
    path          text NOT NULL,
    request_hash  bytea NOT NULL,
    status_code   smallint NOT NULL,
    response_body jsonb,
    location      text,
    created_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (account_id, key)
);
CREATE INDEX api_idempotency_created_idx ON api_idempotency (created_at);

ALTER TABLE api_idempotency ENABLE ROW LEVEL SECURITY;
ALTER TABLE api_idempotency FORCE ROW LEVEL SECURITY;
CREATE POLICY account_isolation ON api_idempotency
    USING (account_id = app_account_id())
    WITH CHECK (account_id = app_account_id());
