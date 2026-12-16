package com.riccioproductions.gymtracker.service;

import com.riccioproductions.gymtracker.model.Esercizio;
import com.riccioproductions.gymtracker.model.EsercizioGiorno;
import com.riccioproductions.gymtracker.model.Giorno;
import com.riccioproductions.gymtracker.repository.EsercizioGiornoRepository;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.function.Function;
import java.util.stream.Collectors;

@Service
public class EsercizioGiornoService {

    private final EsercizioGiornoRepository repository;
    private final GiornoService giornoService;
    private final EsercizioService esercizioService;

    public EsercizioGiornoService(EsercizioGiornoRepository repository,
                                  GiornoService giornoService,
                                  EsercizioService esercizioService) {
        this.repository = repository;
        this.giornoService = giornoService;
        this.esercizioService = esercizioService;
    }

    public List<EsercizioGiorno> trovaPerGiorno(Long giornoId, Long utenteId) {
        giornoService.trovaPerId(giornoId, utenteId); // verifica che il giorno sia dell'utente
        return repository.findByGiornoIdOrderByOrdineAsc(giornoId);
    }

    // L'ordine non lo decide il client: un esercizio nuovo va in fondo, uno modificato resta dov'è
    // (si aggiornano i suoi campi sul posto, senza toccare "ordine"). Per spostarlo si usa riordina().
    // Il giorno viene bloccato fino a fine transazione, così due richieste ravvicinate non si sovrappongono.
    @Transactional
    public EsercizioGiorno salva(Long utenteId, Long giornoId, Long esercizioId, EsercizioGiorno eg) {
        Giorno giorno = giornoService.trovaPerIdPerModifica(giornoId, utenteId);
        Esercizio esercizio = esercizioService.trovaPerId(esercizioId, utenteId);
        if (eg.getRipetizioniMax() != null && eg.getRipetizioniTarget() != null && eg.getRipetizioniMax() < eg.getRipetizioniTarget()) {
            throw new RuntimeException("Il massimo del range non può essere minore del minimo.");
        }

        EsercizioGiorno risultato;
        if (eg.getId() != null) {
            // Modifica: la riga deve essere dell'utente (altrimenti si modificherebbe quella di un altro)
            EsercizioGiorno esistente = repository.findByIdAndGiornoSchedaUtenteId(eg.getId(), utenteId)
                    .orElseThrow(() -> new RuntimeException("Esercizio del giorno non trovato: " + eg.getId()));
            esistente.setEsercizio(esercizio);
            esistente.setSerie(eg.getSerie());
            esistente.setRipetizioniTarget(eg.getRipetizioniTarget());
            esistente.setRipetizioniMax(eg.getRipetizioniMax());
            esistente.setCarico(eg.getCarico());
            esistente.setNote(eg.getNote());
            esistente.setUnilaterale(Boolean.TRUE.equals(eg.getUnilaterale()));
            esistente.setAvvicinamento(Boolean.TRUE.equals(eg.getAvvicinamento()));
            if (!esistente.getGiorno().getId().equals(giornoId)) { // spostato in un altro giorno: va in fondo
                esistente.setGiorno(giorno);
                esistente.setOrdine(prossimoOrdine(giornoId));
            }
            risultato = repository.save(esistente);
        } else {
            eg.setGiorno(giorno);
            eg.setEsercizio(esercizio);
            eg.setOrdine(prossimoOrdine(giornoId));
            risultato = repository.save(eg);
        }
        normalizzaOrdine(giornoId);
        return risultato;
    }

    /** Imposta l'ordine 1..n secondo l'elenco di id ricevuto. L'elenco deve contenere esattamente gli esercizi del giorno. */
    @Transactional
    public List<EsercizioGiorno> riordina(Long utenteId, Long giornoId, List<Long> ids) {
        giornoService.trovaPerIdPerModifica(giornoId, utenteId);
        List<EsercizioGiorno> attuali = repository.findByGiornoIdOrderByOrdineAsc(giornoId);
        Map<Long, EsercizioGiorno> perId = attuali.stream()
                .collect(Collectors.toMap(EsercizioGiorno::getId, Function.identity()));
        if (ids == null || ids.size() != attuali.size() || !new HashSet<>(ids).equals(perId.keySet())) {
            throw new RuntimeException("Ordine non valido: l'elenco non coincide con gli esercizi del giorno.");
        }
        for (int i = 0; i < ids.size(); i++) {
            perId.get(ids.get(i)).setOrdine(i + 1);
        }
        repository.saveAll(attuali);
        return repository.findByGiornoIdOrderByOrdineAsc(giornoId);
    }

    public void elimina(Long id, Long utenteId) {
        repository.findByIdAndGiornoSchedaUtenteId(id, utenteId)
                .orElseThrow(() -> new RuntimeException("Esercizio del giorno non trovato: " + id));
        repository.deleteById(id);
    }

    private int prossimoOrdine(Long giornoId) {
        return repository.findByGiornoIdOrderByOrdineAsc(giornoId).stream()
                .map(EsercizioGiorno::getOrdine).filter(Objects::nonNull)
                .max(Integer::compare).orElse(0) + 1;
    }

    // Dati vecchi con ordine vuoto o doppio: si rinumera 1..n SENZA cambiare la posizione che vedi
    private void normalizzaOrdine(Long giornoId) {
        List<EsercizioGiorno> lista = repository.findByGiornoIdOrderByOrdineAsc(giornoId);
        boolean ok = true;
        for (int i = 0; i < lista.size(); i++) {
            if (!Integer.valueOf(i + 1).equals(lista.get(i).getOrdine())) { ok = false; break; }
        }
        if (ok) return;
        for (int i = 0; i < lista.size(); i++) lista.get(i).setOrdine(i + 1);
        repository.saveAll(lista);
    }
}
