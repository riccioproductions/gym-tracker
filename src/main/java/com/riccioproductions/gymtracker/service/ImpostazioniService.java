package com.riccioproductions.gymtracker.service;

import com.riccioproductions.gymtracker.model.Utente;
import com.riccioproductions.gymtracker.repository.UtenteRepository;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import java.math.BigDecimal;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Set;
import java.util.regex.Pattern;

// Impostazioni dell'app salvate sull'account: valgono su ogni dispositivo.
// Solo le chiavi elencate qui sono ammesse e ogni valore è controllato; il resto viene ignorato.
@Service
public class ImpostazioniService {

    private enum Tipo { NUM, BOOL, ACCENTO, AVVICINAMENTO }

    private static final Map<String, Tipo> CHIAVI = Map.ofEntries(
            Map.entry("passoKg", Tipo.NUM),
            Map.entry("incrementoKg", Tipo.NUM),
            Map.entry("durataObiettivo", Tipo.NUM),
            Map.entry("recuperoDurata", Tipo.NUM),
            Map.entry("recuperoUnilaterale", Tipo.NUM),
            Map.entry("avvicinamentoSerie", Tipo.AVVICINAMENTO),
            Map.entry("avvicinamentoAttivo", Tipo.BOOL),
            Map.entry("storicoSoloMinimo", Tipo.BOOL),
            Map.entry("usaRange", Tipo.BOOL),
            Map.entry("applicaSuggerimenti", Tipo.BOOL),
            Map.entry("recuperoAuto", Tipo.BOOL),
            Map.entry("allarmeApp", Tipo.BOOL),
            Map.entry("vetro", Tipo.BOOL),
            Map.entry("accento", Tipo.ACCENTO));

    private static final Pattern AVVICINAMENTO = Pattern.compile("^$|^\\d{1,3}:\\d{1,2}(,\\d{1,3}:\\d{1,2}){0,9}$");

    private static final Set<String> ACCENTI = Set.of("blu", "verde", "arancione", "viola", "rosso", "bianco");

    private final UtenteRepository utenti;

    public ImpostazioniService(UtenteRepository utenti) {
        this.utenti = utenti;
    }

    @Transactional(readOnly = true)
    public Map<String, Object> leggi(Long utenteId) {
        Map<String, Object> out = new LinkedHashMap<>();
        trova(utenteId).getImpostazioni().forEach((k, v) -> {
            Tipo t = CHIAVI.get(k);
            try {
                if (t == Tipo.NUM) out.put(k, Double.valueOf(v));
                else if (t == Tipo.BOOL) out.put(k, Boolean.valueOf(v));
                else if (t == Tipo.ACCENTO || t == Tipo.AVVICINAMENTO) out.put(k, v);
            } catch (NumberFormatException e) {
                // valore illeggibile: si ignora e il client usa il suo
            }
        });
        return out;
    }

    /** Aggiorna solo le chiavi ricevute (le altre restano). Restituisce tutte le impostazioni salvate. */
    @Transactional
    public Map<String, Object> salva(Long utenteId, Map<String, Object> nuove) {
        Utente u = trova(utenteId);
        for (Map.Entry<String, Object> e : nuove.entrySet()) {
            Tipo t = CHIAVI.get(e.getKey());
            if (t == null) continue; // chiave sconosciuta: ignorata
            Object v = e.getValue();
            String testo;
            if (t == Tipo.NUM && v instanceof Number n
                    && Double.isFinite(n.doubleValue()) && n.doubleValue() >= 0 && n.doubleValue() <= 10000) {
                testo = BigDecimal.valueOf(n.doubleValue()).stripTrailingZeros().toPlainString();
            } else if (t == Tipo.BOOL && v instanceof Boolean b) {
                testo = b.toString();
            } else if (t == Tipo.ACCENTO && v instanceof String s && ACCENTI.contains(s)) {
                testo = s;
            } else if (t == Tipo.AVVICINAMENTO && v instanceof String s && AVVICINAMENTO.matcher(s).matches()) {
                testo = s;
            } else {
                throw new RuntimeException("Impostazione non valida: " + e.getKey());
            }
            u.getImpostazioni().put(e.getKey(), testo);
        }
        utenti.save(u);
        return leggi(utenteId);
    }

    private Utente trova(Long id) {
        return utenti.findById(id).orElseThrow(() -> new RuntimeException("Utente non trovato."));
    }
}
