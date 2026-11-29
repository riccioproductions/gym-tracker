package com.riccioproductions.gymtracker.controller;

import com.riccioproductions.gymtracker.model.Utente;
import com.riccioproductions.gymtracker.service.SerieExtraService;
import org.springframework.security.core.annotation.AuthenticationPrincipal;
import org.springframework.web.bind.annotation.*;
import java.util.Map;

// Risponde sempre con tutte le serie extra dell'allenamento: { esercizioGiornoId: quante }
@RestController
@RequestMapping("/api/allenamenti/{allenamentoId}/serie-extra/{esercizioGiornoId}")
public class SerieExtraController {

    private final SerieExtraService service;

    public SerieExtraController(SerieExtraService service) {
        this.service = service;
    }

    @PostMapping
    public Map<Long, Integer> aggiungi(@AuthenticationPrincipal Utente utente, @PathVariable Long allenamentoId,
                                       @PathVariable Long esercizioGiornoId) {
        return service.aggiungi(utente.getId(), allenamentoId, esercizioGiornoId);
    }

    @DeleteMapping
    public Map<Long, Integer> togli(@AuthenticationPrincipal Utente utente, @PathVariable Long allenamentoId,
                                    @PathVariable Long esercizioGiornoId) {
        return service.togli(utente.getId(), allenamentoId, esercizioGiornoId);
    }
}
