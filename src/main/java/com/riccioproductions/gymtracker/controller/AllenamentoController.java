package com.riccioproductions.gymtracker.controller;

import com.riccioproductions.gymtracker.dto.AllenamentoDto;
import com.riccioproductions.gymtracker.dto.SerieDto;
import com.riccioproductions.gymtracker.model.Utente;
import com.riccioproductions.gymtracker.service.AllenamentoService;
import org.springframework.security.core.annotation.AuthenticationPrincipal;
import org.springframework.web.bind.annotation.*;
import java.util.List;
import java.util.Optional;

@RestController
@RequestMapping("/api/allenamenti")
public class AllenamentoController {

    // Il carico può essere null; lato è "SX"/"DX" per gli esercizi unilaterali, altrimenti null
    public record NuovaSerie(Long esercizioGiornoId, Integer numeroSerie, Integer ripetizioniEffettuate,
                             Double caricoEffettivo, String lato) {}
    public record ModificaSerie(Integer ripetizioniEffettuate, Double caricoEffettivo) {}

    private final AllenamentoService service;

    public AllenamentoController(AllenamentoService service) {
        this.service = service;
    }

    @GetMapping("/in-corso")
    public Optional<AllenamentoDto> inCorso(@AuthenticationPrincipal Utente utente) {
        return service.trovaInCorso(utente.getId()).map(AllenamentoDto::from);
    }

    @PostMapping("/avvia/{giornoId}")
    public AllenamentoDto avvia(@AuthenticationPrincipal Utente utente, @PathVariable Long giornoId) {
        return AllenamentoDto.from(service.avvia(utente.getId(), giornoId));
    }

    @GetMapping("/{id}")
    public AllenamentoDto dettaglio(@AuthenticationPrincipal Utente utente, @PathVariable Long id) {
        return AllenamentoDto.from(service.trovaPerId(id, utente.getId()));
    }

    @GetMapping("/{id}/serie")
    public List<SerieDto> serie(@AuthenticationPrincipal Utente utente, @PathVariable Long id) {
        return service.serieDiAllenamento(utente.getId(), id).stream().map(SerieDto::from).toList();
    }

    @PostMapping("/{id}/serie")
    public SerieDto registraSerie(@AuthenticationPrincipal Utente utente, @PathVariable Long id,
                                  @RequestBody NuovaSerie s) {
        return SerieDto.from(service.registraSerie(utente.getId(), id,
                s.esercizioGiornoId(), s.numeroSerie(), s.ripetizioniEffettuate(), s.caricoEffettivo(), s.lato()));
    }

    // Corregge ripetizioni/carico di una serie già registrata.
    @PutMapping("/{id}/serie/{serieId}")
    public SerieDto modificaSerie(@AuthenticationPrincipal Utente utente, @PathVariable Long id,
                                  @PathVariable Long serieId, @RequestBody ModificaSerie s) {
        return SerieDto.from(service.modificaSerie(utente.getId(), id, serieId,
                s.ripetizioniEffettuate(), s.caricoEffettivo()));
    }

    // Toglie la spunta a una serie.
    @DeleteMapping("/{id}/serie/{serieId}")
    public void eliminaSerie(@AuthenticationPrincipal Utente utente, @PathVariable Long id, @PathVariable Long serieId) {
        service.eliminaSerie(utente.getId(), id, serieId);
    }

    @PutMapping("/{id}/termina")
    public AllenamentoDto termina(@AuthenticationPrincipal Utente utente, @PathVariable Long id) {
        return AllenamentoDto.from(service.termina(utente.getId(), id));
    }

    @DeleteMapping("/{id}")
    public void elimina(@AuthenticationPrincipal Utente utente, @PathVariable Long id) {
        service.elimina(utente.getId(), id);
    }

    @GetMapping("/recenti")
    public List<AllenamentoDto> recenti(@AuthenticationPrincipal Utente utente,
                                        @RequestParam(defaultValue = "8") int limite) {
        return service.recenti(utente.getId(), limite).stream().map(AllenamentoDto::from).toList();
    }
}
