-- Migration #46 : Agrégats journaliers et catégories de sites (CDCT v2 §5.6, parties 3 et 4)
-- Compatible avec le schéma initial `20260325091757_sql_test.sql`.
-- Les domaines sont stockés en ASCII (punycode) : 1 octet/caractère dans les index.

-- 1. Agrégats journaliers (conservés après la purge des mesures détaillées, source de l'Open Data)
CREATE TABLE IF NOT EXISTS `daily_aggregate` (
    `day`         DATE                           NOT NULL,
    `user_id`     INT                            NOT NULL,
    `url_domain`  VARCHAR(253) CHARACTER SET ascii NOT NULL,
    `page_count`  INT UNSIGNED                   NOT NULL DEFAULT 0,
    `total_bytes` BIGINT UNSIGNED                NOT NULL DEFAULT 0,
    `total_co2_g` DECIMAL(12,4)                  NOT NULL DEFAULT 0.0000,
    PRIMARY KEY (`day`, `user_id`, `url_domain`),
    INDEX `idx_daily_aggregate_user_day` (`user_id`, `day`),
    INDEX `idx_daily_aggregate_domain_day` (`url_domain`, `day`),
    CONSTRAINT `fk_daily_aggregate_user`
        FOREIGN KEY (`user_id`) REFERENCES `user` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- 2. Référentiel des catégories de sites (vue organisation sans exposer les domaines)
CREATE TABLE IF NOT EXISTS `site_category` (
    `id`    TINYINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `label` VARCHAR(50)      NOT NULL,
    PRIMARY KEY (`id`),
    UNIQUE KEY `uk_site_category_label` (`label`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- 3. Association domaine -> catégorie (sans FK vers les mesures : un domaine peut être classé avant visite)
CREATE TABLE IF NOT EXISTS `domain_category` (
    `url_domain`  VARCHAR(253) CHARACTER SET ascii NOT NULL,
    `category_id` TINYINT UNSIGNED                 NOT NULL,
    PRIMARY KEY (`url_domain`),
    INDEX `idx_domain_category_cat` (`category_id`),
    CONSTRAINT `fk_domain_category_site_category`
        FOREIGN KEY (`category_id`) REFERENCES `site_category` (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
