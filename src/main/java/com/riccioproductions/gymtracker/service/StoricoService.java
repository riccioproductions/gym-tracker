package com.riccioproductions.gymtracker.service;

import com.riccioproductions.gymtracker.model.Allenamento;
import com.riccioproductions.gymtracker.model.SerieEseguita;
import com.riccioproductions.gymtracker.model.StatoAllenamento;
import com.riccioproductions.gymtracker.repository.SerieEseguitaRepository;
import org.springframework.stereotype.Service;
import java.time.LocalDateTime;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

// Regole di dominio dello storico (prima stavano nel frontend):
//  - negli esercizi unilaterali, per ogni serie conta il lato più debole (meno ripetizioni);
//  - il trend confronta ogni sessione con la precedente dello STESSO giorno: il carico ha priorità sulle ripetizioni;
//  - "ultima volta": le serie dell'ultimo allenamento completato dello stesso giorno.
@Service
public class StoricoService {

    public record SerieVista(Long id, Long esercizioGiornoId, Integer numeroSerie, String lato,
                             Integer ripetizioniEffettuate, Double caricoEffettivo) {}

    /** tipo: "su" | "giu" | "uguale" */
    public record Trend(String tipo, String titolo) {}

    /** serie = tutte (SX e DX); serieMinime = una per serie, col lato più debole (lato = null). */
    public record EsercizioStorico(Long esercizioGiornoId, String nome, List<SerieVista> serie,
                                   List<SerieVista> serieMinime, Trend trend) {}

    public record StoricoVoce(Long id, Long giornoId, String giornoNome, LocalDateTime dataInizio,
                              LocalDateTime dataFine, StatoAllenamento stato, List<EsercizioStorico> esercizi) {}

    private record Riepilogo(int totaleRipetizioni, double caricoMassimo) {}

    private static final Comparator<SerieVista> ORDINE = Comparator
            .comparing((SerieVista s) -> s.numeroSerie(), Comparator.nullsLast(Comparator.<Integer>naturalOrder()))
            .thenComparingInt(s -> "DX".equals(s.lato()) ? 1 : 0);

    private final AllenamentoService allenamenti;
    private final SerieEseguitaRepository serieRepository;

    public StoricoService(AllenamentoService allenamenti, SerieEseguitaRepository serieRepository) {
        this.allenamenti = allenamenti;
        this.serieRepository = serieRepository;
    }

    /** Ultimi allenamenti dell'utente, ognuno con il trend rispetto alla sessione precedente dello stesso giorno. */
    public List<StoricoVoce> recenti(Long utenteId, int limite) {
        List<Allenamento> lista = allenamenti.recenti(utenteId, Math.max(1, Math.min(limite, 100)));
        Map<Long, List<Allenamento>> storiciPerGiorno = new HashMap<>();
        Map<Long, List<SerieEseguita>> cache = new HashMap<>();
        List<StoricoVoce> out = new ArrayList<>();
        for (Allenamento a : lista) {
            List<Allenamento> storico = storiciPerGiorno.computeIfAbsent(
                    a.getGiorno().getId(), g -> allenamenti.storicoPerGiorno(utenteId, g));
            out.add(voce(a, precedente(storico, a), cache));
        }
        return out;
    }

    /** Tutti gli allenamenti di un giorno, dal più recente. */
    public List<StoricoVoce> perGiorno(Long utenteId, Long giornoId) {
        List<Allenamento> storico = allenamenti.storicoPerGiorno(utenteId, giornoId);
        Map<Long, List<SerieEseguita>> cache = new HashMap<>();
        List<StoricoVoce> out = new ArrayList<>();
        for (Allenamento a : storico) {
            out.add(voce(a, precedente(storico, a), cache));
        }
        return out;
    }

    /** Serie (lato più debole) dell'ultimo allenamento completato dello stesso giorno, per esercizio-del-giorno. */
    public Map<Long, List<SerieVista>> ultimaVolta(Long utenteId, Long allenamentoId) {
        Allenamento corrente = allenamenti.trovaPerId(allenamentoId, utenteId);
        Map<Long, List<SerieVista>> out = new LinkedHashMap<>();
        allenamenti.storicoPerGiorno(utenteId, corrente.getGiorno().getId()).stream()
                .filter(a -> !a.getId().equals(allenamentoId) && a.getStato() == StatoAllenamento.COMPLETATO)
                .findFirst()
                .ifPresent(prec -> {
                    for (SerieVista s : compatta(serieRepository.findByAllenamentoId(prec.getId()))) {
                        out.computeIfAbsent(s.esercizioGiornoId(), k -> new ArrayList<>()).add(s);
                    }
                    out.values().forEach(l -> l.sort(ORDINE));
                });
        return out;
    }

    // ---------------------------------------------------------------------------------

    private StoricoVoce voce(Allenamento a, Allenamento prec, Map<Long, List<SerieEseguita>> cache) {
        List<SerieEseguita> serie = serieDi(a.getId(), cache);
        List<SerieVista> tutte = serie.stream().map(s -> vista(s, false)).toList();
        List<SerieVista> minime = compatta(serie);
        Map<Long, Riepilogo> attuale = riepilogo(minime);
        Map<Long, Riepilogo> precedente = prec == null
                ? Map.of() : riepilogo(compatta(serieDi(prec.getId(), cache)));

        // Esercizi nell'ordine in cui compaiono le serie
        Map<Long, String> nomi = new LinkedHashMap<>();
        for (SerieEseguita s : serie) nomi.putIfAbsent(s.getEsercizioGiorno().getId(), nome(s));

        List<EsercizioStorico> esercizi = new ArrayList<>();
        nomi.forEach((egId, nome) -> esercizi.add(new EsercizioStorico(
                egId, nome, ordinate(tutte, egId), ordinate(minime, egId),
                trend(attuale.get(egId), precedente.get(egId)))));

        return new StoricoVoce(a.getId(), a.getGiorno().getId(), a.getGiorno().getNome(),
                a.getDataInizio(), a.getDataFine(), a.getStato(), esercizi);
    }

    private List<SerieEseguita> serieDi(Long allenamentoId, Map<Long, List<SerieEseguita>> cache) {
        return cache.computeIfAbsent(allenamentoId, serieRepository::findByAllenamentoId);
    }

    /** La sessione che precede `a` nello storico (ordinato dal più recente) dello stesso giorno. */
    private static Allenamento precedente(List<Allenamento> storico, Allenamento a) {
        for (int i = 0; i < storico.size() - 1; i++) {
            if (storico.get(i).getId().equals(a.getId())) return storico.get(i + 1);
        }
        return null;
    }

    /** Unisce le sottoserie SX/DX di una stessa serie in una sola, tenendo il lato più debole. Le altre passano invariate. */
    static List<SerieVista> compatta(List<SerieEseguita> serie) {
        Map<String, SerieEseguita> deboli = new HashMap<>();
        for (SerieEseguita s : serie) {
            if (!senzaLato(s)) deboli.merge(chiave(s), s, (a, b) -> rip(b) < rip(a) ? b : a);
        }
        Set<String> fatti = new HashSet<>();
        List<SerieVista> out = new ArrayList<>();
        for (SerieEseguita s : serie) {
            if (senzaLato(s)) out.add(vista(s, false));
            else if (fatti.add(chiave(s))) out.add(vista(deboli.get(chiave(s)), true));
        }
        return out;
    }

    private static Map<Long, Riepilogo> riepilogo(List<SerieVista> serie) {
        Map<Long, Riepilogo> r = new HashMap<>();
        for (SerieVista s : serie) {
            int rip = s.ripetizioniEffettuate() == null ? 0 : s.ripetizioniEffettuate();
            double car = s.caricoEffettivo() == null ? 0 : s.caricoEffettivo();
            r.merge(s.esercizioGiornoId(), new Riepilogo(rip, car), (a, b) -> new Riepilogo(
                    a.totaleRipetizioni() + b.totaleRipetizioni(), Math.max(a.caricoMassimo(), b.caricoMassimo())));
        }
        return r;
    }

    /** Il carico ha priorità sulle ripetizioni. null = nessun confronto possibile. */
    private static Trend trend(Riepilogo att, Riepilogo prec) {
        if (att == null || prec == null) return null;
        if (att.caricoMassimo() > prec.caricoMassimo()) return new Trend("su", "Carico aumentato");
        if (att.caricoMassimo() < prec.caricoMassimo()) return new Trend("giu", "Carico diminuito");
        if (att.totaleRipetizioni() > prec.totaleRipetizioni()) return new Trend("su", "Ripetizioni aumentate");
        if (att.totaleRipetizioni() < prec.totaleRipetizioni()) return new Trend("giu", "Ripetizioni diminuite");
        return new Trend("uguale", "Invariato rispetto alla sessione precedente");
    }

    private static List<SerieVista> ordinate(List<SerieVista> serie, Long esercizioGiornoId) {
        return serie.stream().filter(s -> s.esercizioGiornoId().equals(esercizioGiornoId)).sorted(ORDINE).toList();
    }

    private static SerieVista vista(SerieEseguita s, boolean togliLato) {
        return new SerieVista(s.getId(), s.getEsercizioGiorno().getId(), s.getNumeroSerie(),
                togliLato || senzaLato(s) ? null : s.getLato(), s.getRipetizioniEffettuate(), s.getCaricoEffettivo());
    }

    private static String nome(SerieEseguita s) {
        String n = s.getNomeEsercizio();
        return n != null && !n.isBlank() ? n : s.getEsercizioGiorno().getEsercizio().getNome();
    }

    private static boolean senzaLato(SerieEseguita s) { return s.getLato() == null || s.getLato().isBlank(); }
    private static String chiave(SerieEseguita s) { return s.getEsercizioGiorno().getId() + "_" + s.getNumeroSerie(); }
    private static int rip(SerieEseguita s) { return s.getRipetizioniEffettuate() == null ? 0 : s.getRipetizioniEffettuate(); }
}
