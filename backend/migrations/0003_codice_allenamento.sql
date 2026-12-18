ALTER TABLE `allenamento`
  ADD COLUMN `codice` varchar(40) DEFAULT NULL,
  ADD UNIQUE KEY `uk_allenamento_codice` (`utente_id`,`codice`);
