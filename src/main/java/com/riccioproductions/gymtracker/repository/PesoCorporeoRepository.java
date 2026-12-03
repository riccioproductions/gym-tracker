package com.riccioproductions.gymtracker.repository;

import com.riccioproductions.gymtracker.model.PesoCorporeo;
import org.springframework.data.jpa.repository.JpaRepository;
import java.time.LocalDate;
import java.util.List;
import java.util.Optional;

public interface PesoCorporeoRepository extends JpaRepository<PesoCorporeo, Long> {
    List<PesoCorporeo> findByUtenteIdOrderByDataAsc(Long utenteId);
    Optional<PesoCorporeo> findByUtenteIdAndData(Long utenteId, LocalDate data);
    Optional<PesoCorporeo> findByIdAndUtenteId(Long id, Long utenteId);
}
