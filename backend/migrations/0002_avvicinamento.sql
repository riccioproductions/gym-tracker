CREATE TABLE IF NOT EXISTS `allenamento_avvicinamento` (
  `allenamento_id` bigint NOT NULL,
  `esercizio_giorno_id` bigint NOT NULL,
  `indice` int NOT NULL,
  PRIMARY KEY (`allenamento_id`,`esercizio_giorno_id`,`indice`),
  CONSTRAINT `fk_avvicinamento_allenamento` FOREIGN KEY (`allenamento_id`) REFERENCES `allenamento` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB;
