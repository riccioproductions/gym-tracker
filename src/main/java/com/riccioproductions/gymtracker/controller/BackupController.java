package com.riccioproductions.gymtracker.controller;

import com.riccioproductions.gymtracker.model.Utente;
import com.riccioproductions.gymtracker.service.BackupService;
import org.springframework.http.HttpHeaders;
import org.springframework.http.ResponseEntity;
import org.springframework.security.core.annotation.AuthenticationPrincipal;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;
import java.util.Map;

// Esporta i dati DELL'UTENTE collegato in un unico JSON (solo lettura: il ripristino sta in /api/import).
@RestController
@RequestMapping("/api/export")
public class BackupController {

    private final BackupService service;

    public BackupController(BackupService service) {
        this.service = service;
    }

    @GetMapping
    public ResponseEntity<Map<String, Object>> esporta(@AuthenticationPrincipal Utente utente) {
        return ResponseEntity.ok()
                .header(HttpHeaders.CONTENT_DISPOSITION, "attachment; filename=\"gymtracker-backup.json\"")
                .body(service.esporta(utente.getId()));
    }
}
