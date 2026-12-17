-- Cobros adicionales ligados a un contrato (daños, patios, multas, etc.) y
-- depósito acordado (garantía reembolsable que puede abonarse por partes).

ALTER TABLE contracts
    ADD COLUMN charges jsonb NOT NULL DEFAULT '[]',
    ADD COLUMN deposit_target numeric(18, 4) CHECK (deposit_target > 0);
