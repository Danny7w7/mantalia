-- El acceso a la cuenta de otra persona vale cuando el usuario demuestra que el correo
-- invitado es suyo: abriendo un enlace que le llega. Antes bastaba con registrarse con él.
ALTER TABLE users ADD COLUMN email_verified_at timestamptz;

ALTER TABLE members ADD COLUMN accepted boolean NOT NULL DEFAULT false;

-- Quien ya entraba sigue entrando. No es un cambio de nadie: no va al historial.
ALTER TABLE members NO FORCE ROW LEVEL SECURITY;
ALTER TABLE members DISABLE TRIGGER USER;
UPDATE members m SET accepted = true
FROM users u
WHERE u.id = m.user_id AND u.password_hash IS NOT NULL;
ALTER TABLE members ENABLE TRIGGER USER;
ALTER TABLE members FORCE ROW LEVEL SECURITY;
