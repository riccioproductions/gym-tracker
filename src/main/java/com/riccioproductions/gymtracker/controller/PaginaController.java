package com.riccioproductions.gymtracker.controller;

import jakarta.servlet.http.HttpServletRequest;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.core.io.ClassPathResource;
import org.springframework.http.CacheControl;
import org.springframework.http.MediaType;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;
import org.springframework.web.servlet.support.ServletUriComponentsBuilder;
import org.springframework.web.util.HtmlUtils;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;

@RestController
public class PaginaController {

    private static final String SEGNAPOSTO = "__BASE_URL__";

    private final String urlPubblico;
    private volatile String modello;

    public PaginaController(@Value("${gymtracker.url-pubblico:${GYM_URL_PUBBLICO:}}") String urlPubblico) {
        String u = urlPubblico == null ? "" : urlPubblico.trim();
        while (u.endsWith("/")) u = u.substring(0, u.length() - 1);
        this.urlPubblico = u;
    }

    @GetMapping(value = {"/", "/index.html"}, produces = MediaType.TEXT_HTML_VALUE)
    public ResponseEntity<String> pagina(HttpServletRequest richiesta) throws IOException {
        String html = modello();
        if (html == null) return ResponseEntity.notFound().build();
        String base = urlPubblico.isEmpty()
                ? ServletUriComponentsBuilder.fromContextPath(richiesta).build().toUriString()
                : urlPubblico;
        return ResponseEntity.ok()
                .cacheControl(CacheControl.noCache())
                .contentType(new MediaType(MediaType.TEXT_HTML, StandardCharsets.UTF_8))
                .body(html.replace(SEGNAPOSTO, HtmlUtils.htmlEscape(base)));
    }

    private String modello() throws IOException {
        String m = modello;
        if (m != null) return m;
        ClassPathResource risorsa = new ClassPathResource("static/index.html");
        if (!risorsa.exists()) return null;
        try (InputStream in = risorsa.getInputStream()) {
            m = new String(in.readAllBytes(), StandardCharsets.UTF_8);
        }
        modello = m;
        return m;
    }
}
