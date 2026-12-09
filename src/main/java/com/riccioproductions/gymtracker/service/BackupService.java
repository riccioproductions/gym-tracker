package com.riccioproductions.gymtracker.service;

import com.riccioproductions.gymtracker.repository.AllenamentoRepository;
import com.riccioproductions.gymtracker.repository.EsercizioRepository;
import com.riccioproductions.gymtracker.repository.PesoCorporeoRepository;
import com.riccioproductions.gymtracker.repository.SchedaRepository;
import org.springframework.data.domain.Sort;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import java.time.LocalDateTime;
import java.util.LinkedHashMap;
import java.util.Map;

@Service
public class BackupService {

    private final SchedaRepository schedaRepository;
    private final EsercizioRepository esercizioRepository;
    private final AllenamentoRepository allenamentoRepository;
    private final PesoCorporeoRepository pesoRepository;

    public BackupService(SchedaRepository schedaRepository,
                         EsercizioRepository esercizioRepository,
                         AllenamentoRepository allenamentoRepository,
                         PesoCorporeoRepository pesoRepository) {
        this.schedaRepository = schedaRepository;
        this.esercizioRepository = esercizioRepository;
        this.allenamentoRepository = allenamentoRepository;
        this.pesoRepository = pesoRepository;
    }

    @Transactional(readOnly = true)
    public Map<String, Object> esporta(Long utenteId) {
        Map<String, Object> dati = new LinkedHashMap<>();
        dati.put("versione", 1);
        dati.put("esportatoIl", LocalDateTime.now().toString());
        dati.put("esercizi", esercizioRepository.findByUtenteId(utenteId));
        dati.put("schede", schedaRepository.findByUtenteIdOrderByIdAsc(utenteId));
        dati.put("allenamenti", allenamentoRepository.findByUtenteId(utenteId, Sort.by(Sort.Direction.DESC, "dataInizio")));
        dati.put("peso", pesoRepository.findByUtenteIdOrderByDataAsc(utenteId));
        return dati;
    }
}
