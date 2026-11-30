package com.riccioproductions.gymtracker.service;

import com.riccioproductions.gymtracker.model.Giorno;
import com.riccioproductions.gymtracker.model.Scheda;
import com.riccioproductions.gymtracker.repository.GiornoRepository;
import org.springframework.stereotype.Service;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

@Service
public class GiornoService {

    private final GiornoRepository repository;
    private final SchedaService schedaService;

    public GiornoService(GiornoRepository repository, SchedaService schedaService) {
        this.repository = repository;
        this.schedaService = schedaService;
    }

    public List<Giorno> trovaPerScheda(Long schedaId, Long utenteId) {
        schedaService.trovaPerId(schedaId, utenteId); // verifica che la scheda sia dell'utente
        return repository.findBySchedaIdOrderByOrdineAsc(schedaId);
    }

    public Giorno trovaPerId(Long id, Long utenteId) {
        return repository.findByIdAndSchedaUtenteId(id, utenteId)
                .orElseThrow(() -> new RuntimeException("Giorno non trovato: " + id));
    }

    /** Come trovaPerId, ma blocca il giorno fino a fine transazione: da chiamare solo da metodi @Transactional
     *  che cambiano gli esercizi del giorno o il loro ordine. */
    public Giorno trovaPerIdPerModifica(Long id, Long utenteId) {
        return repository.findForUpdate(id, utenteId)
                .orElseThrow(() -> new RuntimeException("Giorno non trovato: " + id));
    }

    public Giorno salva(Long utenteId, Long schedaId, Giorno giorno) {
        Scheda scheda = schedaService.trovaPerId(schedaId, utenteId);

        if (giorno.getId() != null) {
            Giorno esistente = trovaPerId(giorno.getId(), utenteId);
            esistente.setNome(giorno.getNome());
            if (giorno.getOrdine() != null) esistente.setOrdine(giorno.getOrdine()); // senza valore resta dov'è
            esistente.setScheda(scheda);
            return repository.save(esistente);
        }

        // Un giorno nuovo va sempre in fondo: l'ordine lo decide il server
        giorno.setOrdine(prossimoOrdine(schedaId));
        giorno.setScheda(scheda);
        giorno.setEsercizi(new ArrayList<>());
        return repository.save(giorno);
    }

    public void elimina(Long id, Long utenteId) {
        trovaPerId(id, utenteId);
        repository.deleteById(id);
    }

    private int prossimoOrdine(Long schedaId) {
        return repository.findBySchedaIdOrderByOrdineAsc(schedaId).stream()
                .map(Giorno::getOrdine).filter(Objects::nonNull)
                .max(Integer::compare).orElse(0) + 1;
    }
}
