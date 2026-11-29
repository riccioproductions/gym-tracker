package com.riccioproductions.gymtracker.service;

import com.riccioproductions.gymtracker.repository.AllenamentoRepository;
import com.riccioproductions.gymtracker.repository.EsercizioRepository;
import com.riccioproductions.gymtracker.repository.SchedaRepository;
import org.springframework.data.domain.Sort;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import java.time.LocalDateTime;
import java.util.LinkedHashMap;
import java.util.Map;

// Prepara i dati DELL'UTENTE per l'esportazione (formato letto da ImportService).
@Service
public class BackupService {

    private final SchedaRepository schedaRepository;
    private final EsercizioRepository esercizioRepository;
    private final AllenamentoRepository allenamentoRepository;

    public BackupService(SchedaRepository schedaRepository,
                         EsercizioRepository esercizioRepository,
                         AllenamentoRepository allenamentoRepository) {
        this.schedaRepository = schedaRepository;
        this.esercizioRepository = esercizioRepository;
        this.allenamentoRepository = allenamentoRepository;
    }

    @Transactional(readOnly = true)
    public Map<String, Object> esporta(Long utenteId) {
        Map<String, Object> dati = new LinkedHashMap<>();
        dati.put("versione", 1);
        dati.put("esportatoIl", LocalDateTime.now().toString());
        dati.put("esercizi", esercizioRepository.findByUtenteId(utenteId));
        dati.put("schede", schedaRepository.findByUtenteIdOrderByIdAsc(utenteId));
        dati.put("allenamenti", allenamentoRepository.findByUtenteId(utenteId, Sort.by(Sort.Direction.DESC, "dataInizio")));
        return dati;
    }
}
