package com.riccioproductions.gymtracker.service;

import com.riccioproductions.gymtracker.model.PesoCorporeo;
import com.riccioproductions.gymtracker.repository.PesoCorporeoRepository;
import com.riccioproductions.gymtracker.repository.UtenteRepository;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import java.time.LocalDate;
import java.time.format.DateTimeParseException;
import java.util.List;

// Peso corporeo: una misurazione per giorno. Se per quel giorno esiste già, viene aggiornata.
// Le regole (limiti, date) stanno qui: il client mostra soltanto.
@Service
public class PesoCorporeoService {

    private static final double KG_MIN = 20;
    private static final double KG_MAX = 500;

    private final PesoCorporeoRepository repository;
    private final UtenteRepository utenti;

    public PesoCorporeoService(PesoCorporeoRepository repository, UtenteRepository utenti) {
        this.repository = repository;
        this.utenti = utenti;
    }

    /** Tutte le misurazioni dell'utente, dalla più vecchia. */
    public List<PesoCorporeo> elenco(Long utenteId) {
        return repository.findByUtenteIdOrderByDataAsc(utenteId);
    }

    @Transactional
    public PesoCorporeo salva(Long utenteId, String dataTesto, Double kg) {
        if (dataTesto == null || dataTesto.isBlank()) {
            throw new RuntimeException("Scegli la data.");
        }
        LocalDate data;
        try {
            data = LocalDate.parse(dataTesto.trim());
        } catch (DateTimeParseException e) {
            throw new RuntimeException("Data non valida.");
        }
        if (data.isAfter(LocalDate.now())) {
            throw new RuntimeException("La data non può essere nel futuro.");
        }
        if (data.isBefore(LocalDate.of(1900, 1, 1))) {
            throw new RuntimeException("Data non valida.");
        }
        if (kg == null || kg.isNaN() || kg < KG_MIN || kg > KG_MAX) {
            throw new RuntimeException("Il peso deve essere tra " + (int) KG_MIN + " e " + (int) KG_MAX + " kg.");
        }
        double arrotondato = Math.round(kg * 100) / 100.0;

        PesoCorporeo p = repository.findByUtenteIdAndData(utenteId, data).orElseGet(PesoCorporeo::new);
        if (p.getId() == null) {
            p.setUtente(utenti.getReferenceById(utenteId));
            p.setData(data);
        }
        p.setKg(arrotondato);
        return repository.save(p);
    }

    public void elimina(Long id, Long utenteId) {
        PesoCorporeo p = repository.findByIdAndUtenteId(id, utenteId)
                .orElseThrow(() -> new RuntimeException("Misurazione non trovata: " + id));
        repository.delete(p);
    }
}
