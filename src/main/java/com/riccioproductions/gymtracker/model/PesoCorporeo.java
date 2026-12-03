package com.riccioproductions.gymtracker.model;

import com.fasterxml.jackson.annotation.JsonIgnore;
import jakarta.persistence.*;
import lombok.Data;
import java.time.LocalDate;

// Una misurazione del peso corporeo (al massimo una per utente e per giorno).
@Entity
@Data
@Table(name = "peso_corporeo",
       uniqueConstraints = @UniqueConstraint(name = "uk_peso_utente_data", columnNames = {"utente_id", "data"}))
public class PesoCorporeo {

    @Id
    @GeneratedValue(strategy = GenerationType.IDENTITY)
    private Long id;

    @JsonIgnore
    @ManyToOne
    @JoinColumn(name = "utente_id", nullable = false)
    private Utente utente;

    @Column(nullable = false)
    private LocalDate data;

    @Column(nullable = false)
    private Double kg;
}
