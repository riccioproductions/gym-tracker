package com.riccioproductions.gymtracker.model;

import com.fasterxml.jackson.annotation.JsonIgnore;
import jakarta.persistence.*;
import lombok.Data;
import java.time.LocalDateTime;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

@Entity
@Data
public class Allenamento {

    @Id
    @GeneratedValue(strategy = GenerationType.IDENTITY)
    private Long id;

    @JsonIgnore
    @ManyToOne
    @JoinColumn(name = "utente_id")
    private Utente utente;

    @ManyToOne
    @JoinColumn(name = "giorno_id", nullable = false)
    private Giorno giorno;

    private LocalDateTime dataInizio;
    private LocalDateTime dataFine;

    @Enumerated(EnumType.STRING)
    private StatoAllenamento stato;

    @OneToMany(mappedBy = "allenamento", cascade = CascadeType.ALL, orphanRemoval = true)
    private List<SerieEseguita> serieEseguite = new ArrayList<>();

    // Serie aggiunte in più rispetto alla scheda durante questo allenamento: { esercizioGiornoId: quante }
    // Si cancellano da sole con l'allenamento.
    @ElementCollection
    @CollectionTable(name = "allenamento_serie_extra", joinColumns = @JoinColumn(name = "allenamento_id"))
    @MapKeyColumn(name = "esercizio_giorno_id")
    @Column(name = "quantita")
    private Map<Long, Integer> serieExtra = new HashMap<>();
}
