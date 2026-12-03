package com.riccioproductions.gymtracker.controller;

import com.riccioproductions.gymtracker.model.PesoCorporeo;
import com.riccioproductions.gymtracker.model.Utente;
import com.riccioproductions.gymtracker.service.PesoCorporeoService;
import org.springframework.security.core.annotation.AuthenticationPrincipal;
import org.springframework.web.bind.annotation.*;
import java.util.List;

// Peso corporeo dell'utente collegato. data in formato AAAA-MM-GG.
@RestController
@RequestMapping("/api/peso")
public class PesoCorporeoController {

    public record Misurazione(String data, Double kg) {}

    private final PesoCorporeoService service;

    public PesoCorporeoController(PesoCorporeoService service) {
        this.service = service;
    }

    // Dalla misurazione più vecchia alla più recente
    @GetMapping
    public List<PesoCorporeo> elenco(@AuthenticationPrincipal Utente utente) {
        return service.elenco(utente.getId());
    }

    // Crea la misurazione del giorno, o la aggiorna se esiste già
    @PostMapping
    public PesoCorporeo salva(@AuthenticationPrincipal Utente utente, @RequestBody Misurazione m) {
        return service.salva(utente.getId(), m.data(), m.kg());
    }

    @DeleteMapping("/{id}")
    public void elimina(@AuthenticationPrincipal Utente utente, @PathVariable Long id) {
        service.elimina(id, utente.getId());
    }
}
