package com.riccioproductions.gymtracker.controller;

import com.riccioproductions.gymtracker.model.Utente;
import com.riccioproductions.gymtracker.service.StoricoService;
import com.riccioproductions.gymtracker.service.StoricoService.Andamento;
import com.riccioproductions.gymtracker.service.StoricoService.SerieVista;
import com.riccioproductions.gymtracker.service.StoricoService.StoricoVoce;
import org.springframework.security.core.annotation.AuthenticationPrincipal;
import org.springframework.web.bind.annotation.*;
import java.util.List;
import java.util.Map;

@RestController
@RequestMapping("/api/storico")
public class StoricoController {

    private final StoricoService service;

    public StoricoController(StoricoService service) {
        this.service = service;
    }

    // Ultimi allenamenti, già con riepilogo per esercizio e trend
    @GetMapping("/recenti")
    public List<StoricoVoce> recenti(@AuthenticationPrincipal Utente utente,
                                     @RequestParam(defaultValue = "8") int limite) {
        return service.recenti(utente.getId(), limite);
    }

    @GetMapping("/giorno/{giornoId}")
    public List<StoricoVoce> perGiorno(@AuthenticationPrincipal Utente utente, @PathVariable Long giornoId) {
        return service.perGiorno(utente.getId(), giornoId);
    }

    // "Ultima volta" per l'allenamento indicato: { esercizioGiornoId: [serie…] }
    @GetMapping("/ultima-volta/{allenamentoId}")
    public Map<Long, List<SerieVista>> ultimaVolta(@AuthenticationPrincipal Utente utente,
                                                   @PathVariable Long allenamentoId) {
        return service.ultimaVolta(utente.getId(), allenamentoId);
    }

    // Andamento del carico massimo, sessione per sessione, dell'esercizio attualmente nello slot indicato
    @GetMapping("/andamento/{esercizioGiornoId}")
    public Andamento andamento(@AuthenticationPrincipal Utente utente, @PathVariable Long esercizioGiornoId) {
        return service.andamento(utente.getId(), esercizioGiornoId);
    }
}
