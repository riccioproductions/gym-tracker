package com.riccioproductions.gymtracker.controller;

import com.riccioproductions.gymtracker.model.Utente;
import com.riccioproductions.gymtracker.service.ImpostazioniService;
import org.springframework.security.core.annotation.AuthenticationPrincipal;
import org.springframework.web.bind.annotation.*;
import java.util.Map;

// Impostazioni dell'app legate all'account (valgono su ogni dispositivo)
@RestController
@RequestMapping("/api/impostazioni")
public class ImpostazioniController {

    private final ImpostazioniService service;

    public ImpostazioniController(ImpostazioniService service) {
        this.service = service;
    }

    @GetMapping
    public Map<String, Object> leggi(@AuthenticationPrincipal Utente utente) {
        return service.leggi(utente.getId());
    }

    @PutMapping
    public Map<String, Object> salva(@AuthenticationPrincipal Utente utente, @RequestBody Map<String, Object> corpo) {
        return service.salva(utente.getId(), corpo);
    }
}
