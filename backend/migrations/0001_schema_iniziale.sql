SET FOREIGN_KEY_CHECKS = 0;
CREATE TABLE IF NOT EXISTS `allenamento` (
  `id` bigint NOT NULL AUTO_INCREMENT,
  `data_fine` datetime(6) DEFAULT NULL,
  `data_inizio` datetime(6) DEFAULT NULL,
  `stato` enum('COMPLETATO','IN_CORSO') DEFAULT NULL,
  `giorno_id` bigint NOT NULL,
  `utente_id` bigint DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `FKrvapuewrbyb0l4x6bdn3ce4t0` (`giorno_id`),
  KEY `FKj8ui0dnue8wrugj8q4vqb0h6p` (`utente_id`),
  CONSTRAINT `FKj8ui0dnue8wrugj8q4vqb0h6p` FOREIGN KEY (`utente_id`) REFERENCES `utente` (`id`),
  CONSTRAINT `FKrvapuewrbyb0l4x6bdn3ce4t0` FOREIGN KEY (`giorno_id`) REFERENCES `giorno` (`id`)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS `allenamento_serie_extra` (
  `allenamento_id` bigint NOT NULL,
  `quantita` int DEFAULT NULL,
  `esercizio_giorno_id` bigint NOT NULL,
  PRIMARY KEY (`allenamento_id`,`esercizio_giorno_id`),
  CONSTRAINT `FKg2n1f7vvd33c2odqm4fjquqtn` FOREIGN KEY (`allenamento_id`) REFERENCES `allenamento` (`id`)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS `esercizio` (
  `id` bigint NOT NULL AUTO_INCREMENT,
  `gruppo_muscolare` varchar(50) DEFAULT NULL,
  `nome` varchar(100) NOT NULL,
  `utente_id` bigint DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `uk_esercizio_utente_nome` (`utente_id`,`nome`),
  CONSTRAINT `FK7ua1bld0pmchcuh7ldlnedwpp` FOREIGN KEY (`utente_id`) REFERENCES `utente` (`id`)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS `esercizio_giorno` (
  `id` bigint NOT NULL AUTO_INCREMENT,
  `carico` double DEFAULT NULL,
  `note` varchar(255) DEFAULT NULL,
  `ordine` int DEFAULT NULL,
  `ripetizioni_target` int DEFAULT NULL,
  `serie` int DEFAULT NULL,
  `esercizio_id` bigint NOT NULL,
  `giorno_id` bigint NOT NULL,
  `unilaterale` bit(1) DEFAULT NULL,
  `ripetizioni_max` int DEFAULT NULL,
  `avvicinamento` bit(1) DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `FK92kr5ds2rh17f1lxd15roy8th` (`esercizio_id`),
  KEY `FKojqru2k48gvl32cmuhxacoged` (`giorno_id`),
  CONSTRAINT `FK92kr5ds2rh17f1lxd15roy8th` FOREIGN KEY (`esercizio_id`) REFERENCES `esercizio` (`id`),
  CONSTRAINT `FKojqru2k48gvl32cmuhxacoged` FOREIGN KEY (`giorno_id`) REFERENCES `giorno` (`id`),
  CONSTRAINT `esercizio_giorno_chk_1` CHECK (((`ripetizioni_max` <= 1000) and (`ripetizioni_max` >= 1)))
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS `giorno` (
  `id` bigint NOT NULL AUTO_INCREMENT,
  `nome` varchar(100) NOT NULL,
  `ordine` int DEFAULT NULL,
  `scheda_id` bigint NOT NULL,
  PRIMARY KEY (`id`),
  KEY `FK171skawf1rw63j578vexslhk0` (`scheda_id`),
  CONSTRAINT `FK171skawf1rw63j578vexslhk0` FOREIGN KEY (`scheda_id`) REFERENCES `scheda` (`id`)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS `peso_corporeo` (
  `id` bigint NOT NULL AUTO_INCREMENT,
  `data` date NOT NULL,
  `kg` double NOT NULL,
  `utente_id` bigint NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `uk_peso_utente_data` (`utente_id`,`data`),
  CONSTRAINT `FKn11u6h6mo0nbkfhnevnm9663h` FOREIGN KEY (`utente_id`) REFERENCES `utente` (`id`)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS `push_sottoscrizione` (
  `id` bigint NOT NULL AUTO_INCREMENT,
  `auth` varchar(100) NOT NULL,
  `endpoint` varchar(600) NOT NULL,
  `p256dh` varchar(200) NOT NULL,
  `utente_id` bigint NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `uk_push_endpoint` (`endpoint`),
  KEY `FK2hfp74oahmii6dfjscbrcghi9` (`utente_id`),
  CONSTRAINT `FK2hfp74oahmii6dfjscbrcghi9` FOREIGN KEY (`utente_id`) REFERENCES `utente` (`id`)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS `scheda` (
  `id` bigint NOT NULL AUTO_INCREMENT,
  `data_creazione` date DEFAULT NULL,
  `descrizione` varchar(255) DEFAULT NULL,
  `nome` varchar(100) NOT NULL,
  `utente_id` bigint DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `FKkk025mkmbdubfnsn8qwt9tiw3` (`utente_id`),
  CONSTRAINT `FKkk025mkmbdubfnsn8qwt9tiw3` FOREIGN KEY (`utente_id`) REFERENCES `utente` (`id`)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS `serie_eseguita` (
  `id` bigint NOT NULL AUTO_INCREMENT,
  `carico_effettivo` double DEFAULT NULL,
  `numero_serie` int DEFAULT NULL,
  `ripetizioni_effettuate` int DEFAULT NULL,
  `timestamp_completamento` datetime(6) DEFAULT NULL,
  `allenamento_id` bigint NOT NULL,
  `esercizio_giorno_id` bigint NOT NULL,
  `nome_esercizio` varchar(255) DEFAULT NULL,
  `lato` varchar(2) DEFAULT NULL,
  `esercizio_id` bigint DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `FK3iutp7keth40wdyi7osxmclxo` (`allenamento_id`),
  KEY `FKkg78b538r6q1wb0ohpa9v5gkk` (`esercizio_giorno_id`),
  KEY `FKtralwoa44ila3gia3v070veop` (`esercizio_id`),
  CONSTRAINT `FK3iutp7keth40wdyi7osxmclxo` FOREIGN KEY (`allenamento_id`) REFERENCES `allenamento` (`id`),
  CONSTRAINT `FKkg78b538r6q1wb0ohpa9v5gkk` FOREIGN KEY (`esercizio_giorno_id`) REFERENCES `esercizio_giorno` (`id`),
  CONSTRAINT `FKtralwoa44ila3gia3v070veop` FOREIGN KEY (`esercizio_id`) REFERENCES `esercizio` (`id`)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS `utente` (
  `id` bigint NOT NULL AUTO_INCREMENT,
  `data_creazione` datetime(6) DEFAULT NULL,
  `password_hash` varchar(255) NOT NULL,
  `username` varchar(30) NOT NULL,
  `email` varchar(254) DEFAULT NULL,
  `reset_codice_hash` varchar(255) DEFAULT NULL,
  `reset_scadenza` datetime(6) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `UK2vq82crxh3p7upassu0k1kmte` (`username`),
  UNIQUE KEY `UKgxvq4mjswnupehxnp35vawmo2` (`email`)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS `utente_impostazioni` (
  `utente_id` bigint NOT NULL,
  `valore` varchar(40) DEFAULT NULL,
  `chiave` varchar(40) NOT NULL,
  PRIMARY KEY (`utente_id`,`chiave`),
  CONSTRAINT `FK375tybpn92jhwbmal8pk36i90` FOREIGN KEY (`utente_id`) REFERENCES `utente` (`id`)
) ENGINE=InnoDB;
SET FOREIGN_KEY_CHECKS = 1;
