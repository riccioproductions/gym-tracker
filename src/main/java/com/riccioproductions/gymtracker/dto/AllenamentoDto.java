package com.riccioproductions.gymtracker.dto;

import com.riccioproductions.gymtracker.model.Allenamento;
import com.riccioproductions.gymtracker.model.StatoAllenamento;
import java.time.LocalDateTime;
import java.util.HashMap;
import java.util.Map;

// Ciò che l'API restituisce di un allenamento. Il giorno è solo { id, nome } (non tutto il suo grafo di esercizi)
// e le serie eseguite si chiedono a parte (/api/allenamenti/{id}/serie).
public record AllenamentoDto(Long id, GiornoRif giorno, LocalDateTime dataInizio, LocalDateTime dataFine,
                             StatoAllenamento stato, Map<Long, Integer> serieExtra) {

    public record GiornoRif(Long id, String nome) {}

    public static AllenamentoDto from(Allenamento a) {
        return new AllenamentoDto(
                a.getId(),
                new GiornoRif(a.getGiorno().getId(), a.getGiorno().getNome()),
                a.getDataInizio(), a.getDataFine(), a.getStato(),
                new HashMap<>(a.getSerieExtra()));
    }
}
