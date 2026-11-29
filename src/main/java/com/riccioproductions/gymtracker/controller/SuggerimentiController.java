package com.riccioproductions.gymtracker.controller;

import com.riccioproductions.gymtracker.model.Utente;
import com.riccioproductions.gymtracker.service.SuggerimentiService;
import com.riccioproductions.gymtracker.service.SuggerimentiService.Suggerimento;
import org.springframework.security.core.annotation.AuthenticationPrincipal;
import org.springframework.web.bind.annotation.*;
import java.util.List;
import java.util.Map;

@RestController
@RequestMapping("/api/suggerimenti")
public class SuggerimentiController {

    private final SuggerimentiService service;

    public SuggerimentiController(SuggerimentiService service) {
        this.service = service;
    }

    // Suggerimenti di carico per un allenamento (di solito appena terminato)
    @GetMapping("/{allenamentoId}")
    public List<Suggerimento> suggerimenti(@AuthenticationPrincipal Utente utente, @PathVariable Long allenamentoId,
                                           @RequestParam(defaultValue = "2") double incremento) {
        return service.calcola(utente.getId(), allenamentoId, incremento);
    }

    // Applica i carichi suggeriti alla scheda (ricalcolati dal server, non inviati dal client)
    @PostMapping("/{allenamentoId}/applica")
    public Map<String, Integer> applica(@AuthenticationPrincipal Utente utente, @PathVariable Long allenamentoId,
                                        @RequestParam(defaultValue = "2") double incremento) {
        return Map.of("aggiornati", service.applica(utente.getId(), allenamentoId, incremento));
    }
}
