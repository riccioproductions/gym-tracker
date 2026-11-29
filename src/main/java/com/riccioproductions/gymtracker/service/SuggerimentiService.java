package com.riccioproductions.gymtracker.service;

import com.riccioproductions.gymtracker.model.Allenamento;
import com.riccioproductions.gymtracker.model.EsercizioGiorno;
import com.riccioproductions.gymtracker.model.SerieEseguita;
import com.riccioproductions.gymtracker.repository.EsercizioGiornoRepository;
import com.riccioproductions.gymtracker.repository.SerieEseguitaRepository;
import com.riccioproductions.gymtracker.service.StoricoService.SerieVista;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import java.math.BigDecimal;
import java.util.ArrayList;
import java.util.List;

// Progressione del carico (prima nel frontend), per gli esercizi con rep range (min-max):
//  - qualche serie sotto il minimo        -> riduci il carico dell'incremento;
//  - tutte le serie fatte, tutte >= max   -> aumenta il carico dell'incremento.
// Negli unilaterali conta il lato più debole. Si calcola sempre dai dati salvati dell'allenamento.
@Service
public class SuggerimentiService {

    /** tipo: "su" | "giu"; nuovoCarico è null se nelle serie non c'era alcun carico. */
    public record Suggerimento(Long esercizioGiornoId, String nome, String tipo, Double nuovoCarico, String testo) {}

    private static final double CARICO_MAX = 1000; // come il @DecimalMax di EsercizioGiorno

    private final AllenamentoService allenamenti;
    private final EsercizioGiornoRepository esercizioGiornoRepository;
    private final SerieEseguitaRepository serieRepository;

    public SuggerimentiService(AllenamentoService allenamenti,
                               EsercizioGiornoRepository esercizioGiornoRepository,
                               SerieEseguitaRepository serieRepository) {
        this.allenamenti = allenamenti;
        this.esercizioGiornoRepository = esercizioGiornoRepository;
        this.serieRepository = serieRepository;
    }

    public List<Suggerimento> calcola(Long utenteId, Long allenamentoId, double incremento) {
        if (Double.isNaN(incremento) || incremento <= 0 || incremento > 20) {
            throw new RuntimeException("Incremento del carico non valido.");
        }
        Allenamento allenamento = allenamenti.trovaPerId(allenamentoId, utenteId);
        List<EsercizioGiorno> esercizi = esercizioGiornoRepository.findByGiornoIdOrderByOrdineAsc(allenamento.getGiorno().getId());
        List<SerieEseguita> tutte = serieRepository.findByAllenamentoId(allenamentoId);

        List<Suggerimento> out = new ArrayList<>();
        for (EsercizioGiorno eg : esercizi) {
            Integer min = eg.getRipetizioniTarget();
            Integer max = eg.getRipetizioniMax();
            if (min == null || max == null || min == 0 || max == 0) continue; // senza range non c'è suggerimento

            List<SerieVista> fatte = StoricoService.compatta(
                    tutte.stream().filter(s -> s.getEsercizioGiorno().getId().equals(eg.getId())).toList());
            if (fatte.isEmpty()) continue;

            List<Integer> rip = fatte.stream().map(s -> s.ripetizioniEffettuate() == null ? 0 : s.ripetizioniEffettuate()).toList();
            Double base = fatte.stream().map(SerieVista::caricoEffettivo).filter(c -> c != null)
                    .max(Double::compare).orElse(null);
            String nome = eg.getEsercizio().getNome();

            if (rip.stream().anyMatch(r -> r < min)) {
                Double n = nuovoCarico(base, -incremento);
                out.add(new Suggerimento(eg.getId(), nome, "giu", n, "Eseguite serie sotto le " + min + " rip. "
                        + (n == null ? "Abbassa il carico." : "Prova " + fmt(n) + " kg (−" + fmt(incremento) + "kg).")));
            } else if (fatte.size() >= (eg.getSerie() == null ? 1 : eg.getSerie()) && rip.stream().allMatch(r -> r >= max)) {
                Double n = nuovoCarico(base, incremento);
                out.add(new Suggerimento(eg.getId(), nome, "su", n, "Raggiunte " + max + " rip in tutte le serie. "
                        + (n == null ? "Aumenta il carico." : "Prova " + fmt(n) + " kg (+" + fmt(incremento) + "kg).")));
            }
        }
        return out;
    }

    /** Aggiorna il carico degli esercizi nella scheda con i valori suggeriti, in un'unica transazione. Restituisce quanti ne ha aggiornati. */
    @Transactional
    public int applica(Long utenteId, Long allenamentoId, double incremento) {
        int aggiornati = 0;
        for (Suggerimento s : calcola(utenteId, allenamentoId, incremento)) {
            if (s.nuovoCarico() == null) continue;
            EsercizioGiorno eg = esercizioGiornoRepository.findByIdAndGiornoSchedaUtenteId(s.esercizioGiornoId(), utenteId)
                    .orElseThrow(() -> new RuntimeException("Esercizio del giorno non trovato: " + s.esercizioGiornoId()));
            eg.setCarico(s.nuovoCarico());
            esercizioGiornoRepository.save(eg);
            aggiornati++;
        }
        return aggiornati;
    }

    private static Double nuovoCarico(Double base, double delta) {
        if (base == null) return null;
        double n = Math.round((base + delta) * 100) / 100.0;
        return Math.min(CARICO_MAX, Math.max(0, n));
    }

    /** 62.5 -> "62,5"; 62.0 -> "62" */
    private static String fmt(double n) {
        return BigDecimal.valueOf(n).stripTrailingZeros().toPlainString().replace('.', ',');
    }
}
