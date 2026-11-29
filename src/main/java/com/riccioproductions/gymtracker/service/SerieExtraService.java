package com.riccioproductions.gymtracker.service;

import com.riccioproductions.gymtracker.model.Allenamento;
import com.riccioproductions.gymtracker.model.EsercizioGiorno;
import com.riccioproductions.gymtracker.model.StatoAllenamento;
import com.riccioproductions.gymtracker.repository.AllenamentoRepository;
import com.riccioproductions.gymtracker.repository.EsercizioGiornoRepository;
import com.riccioproductions.gymtracker.repository.SerieEseguitaRepository;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import java.util.HashMap;
import java.util.Map;

// Serie aggiuntive di un allenamento in corso (oltre a quelle previste in scheda).
// Le regole stanno qui: il client mostra soltanto.
@Service
public class SerieExtraService {

    private static final int MAX_SERIE = 100; // come il limite sul numero di serie registrabili

    private final AllenamentoService allenamenti;
    private final AllenamentoRepository allenamentoRepository;
    private final EsercizioGiornoRepository esercizioGiornoRepository;
    private final SerieEseguitaRepository serieRepository;

    public SerieExtraService(AllenamentoService allenamenti,
                             AllenamentoRepository allenamentoRepository,
                             EsercizioGiornoRepository esercizioGiornoRepository,
                             SerieEseguitaRepository serieRepository) {
        this.allenamenti = allenamenti;
        this.allenamentoRepository = allenamentoRepository;
        this.esercizioGiornoRepository = esercizioGiornoRepository;
        this.serieRepository = serieRepository;
    }

    /** Aggiunge una serie a un esercizio. Restituisce tutte le serie extra dell'allenamento. */
    @Transactional
    public Map<Long, Integer> aggiungi(Long utenteId, Long allenamentoId, Long esercizioGiornoId) {
        Allenamento a = inCorso(utenteId, allenamentoId);
        EsercizioGiorno eg = esercizioDelGiorno(utenteId, a, esercizioGiornoId);
        int extra = a.getSerieExtra().getOrDefault(esercizioGiornoId, 0);
        if (base(eg) + extra >= MAX_SERIE) {
            throw new RuntimeException("Numero massimo di serie raggiunto.");
        }
        a.getSerieExtra().put(esercizioGiornoId, extra + 1);
        return new HashMap<>(allenamentoRepository.save(a).getSerieExtra());
    }

    /** Toglie l'ultima serie aggiuntiva, solo se non è ancora stata registrata. */
    @Transactional
    public Map<Long, Integer> togli(Long utenteId, Long allenamentoId, Long esercizioGiornoId) {
        Allenamento a = inCorso(utenteId, allenamentoId);
        EsercizioGiorno eg = esercizioDelGiorno(utenteId, a, esercizioGiornoId);
        int extra = a.getSerieExtra().getOrDefault(esercizioGiornoId, 0);
        if (extra <= 0) {
            throw new RuntimeException("Non ci sono serie aggiuntive da togliere.");
        }
        int ultima = base(eg) + extra; // numero dell'ultima serie
        boolean registrata = serieRepository.findByAllenamentoId(allenamentoId).stream()
                .anyMatch(s -> s.getEsercizioGiorno().getId().equals(esercizioGiornoId)
                        && s.getNumeroSerie() != null && s.getNumeroSerie() >= ultima);
        if (registrata) {
            throw new RuntimeException("Questa serie è già stata registrata: annullala prima di toglierla.");
        }
        if (extra == 1) a.getSerieExtra().remove(esercizioGiornoId);
        else a.getSerieExtra().put(esercizioGiornoId, extra - 1);
        return new HashMap<>(allenamentoRepository.save(a).getSerieExtra());
    }

    private Allenamento inCorso(Long utenteId, Long allenamentoId) {
        Allenamento a = allenamenti.trovaPerId(allenamentoId, utenteId);
        if (a.getStato() != StatoAllenamento.IN_CORSO) {
            throw new RuntimeException("L'allenamento è già terminato.");
        }
        return a;
    }

    private EsercizioGiorno esercizioDelGiorno(Long utenteId, Allenamento a, Long esercizioGiornoId) {
        EsercizioGiorno eg = esercizioGiornoRepository.findByIdAndGiornoSchedaUtenteId(esercizioGiornoId, utenteId)
                .orElseThrow(() -> new RuntimeException("EsercizioGiorno non trovato: " + esercizioGiornoId));
        if (!eg.getGiorno().getId().equals(a.getGiorno().getId())) {
            throw new RuntimeException("L'esercizio non appartiene al giorno di questo allenamento");
        }
        return eg;
    }

    private static int base(EsercizioGiorno eg) {
        return eg.getSerie() == null ? 1 : eg.getSerie();
    }
}
