package com.riccioproductions.gymtracker.dto;

import com.riccioproductions.gymtracker.model.SerieEseguita;
import java.time.LocalDateTime;

// Una serie registrata. L'esercizio-del-giorno è solo { id }: il frontend lo usa per raggruppare le serie.
public record SerieDto(Long id, EsercizioGiornoRif esercizioGiorno, String nomeEsercizio, Integer numeroSerie,
                       String lato, Integer ripetizioniEffettuate, Double caricoEffettivo,
                       LocalDateTime timestampCompletamento) {

    public record EsercizioGiornoRif(Long id) {}

    public static SerieDto from(SerieEseguita s) {
        return new SerieDto(
                s.getId(),
                new EsercizioGiornoRif(s.getEsercizioGiorno().getId()),
                s.getNomeEsercizio(), s.getNumeroSerie(), s.getLato(),
                s.getRipetizioniEffettuate(), s.getCaricoEffettivo(), s.getTimestampCompletamento());
    }
}
