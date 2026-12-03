# ADR-0066: Redraw del terminale guidato dal danno (D7)

## Status

Accepted — implementato (T0–T5, gate verde).

## Contesto

Il terminale era **render-bound** sotto output di massa: per ogni `DEV_WRITE`
(tasto ecoato, riga di output) `Term::feed` chiamava `render()` +
`flush_display()`, e il driver copiava l'intera superficie (4 MB a 1280×800)
con due comandi virtio + `notify` MMIO in polling. Il collo di bottiglia
dominante non era il disegno ma il trasferimento full-screen (~6,5M cicli
per tasto, di cui ~4 MB di DMA).

## Decisione

Il redraw diventa **guidato dal danno**, con trasferimento parziale:

1. **Danno esplicito** (`Damage` in coordinate pixel, half-open): ogni punto
   che scrive pixel dichiara il proprio rettangolo. Il trasferimento al
   device manda solo quel rettangolo (`GPU_DISPLAY_FLUSH` con `x,y,w,h`),
   e nulla se il danno è vuoto. Il full-screen resta solo dopo `PRESENT`
   e `resize`.
2. **`flush_display` parziale**: decodifica il rect dal wire, clippato alla
   geometria; `w==0 || h==0` → full-screen (compatibile con il comportamento
   precedente che mandava `(0,0)`).
3. **Niente `volatile` sul framebuffer**: è RAM normale, letta via DMA dopo
   il `FLUSH`. Scritture con store normali e copie bulk.
4. **Bg layer precomposta** (`bg_layer: Vec<u8>`, BGRA): fondo di pagina +
   BMP centrato composto una sola volta (avvio e resize); il render copia
   la banda di `bg_layer` per riga e disegna solo l'inchiostro dei glifi.
5. **Scroll condizionato**: se lo sfondo è riga-invariante, si spostano i
   pixel del framebuffer di una cella e si ridisegna solo l'ultima riga;
   altrimenti si ricompone l'intera area griglia dalla bg layer.

## Invarianti (da non violare)

- **I1 — stesso modello, stessi pixel.** Scroll incrementale e ridisegno
  completo producono lo stesso framebuffer byte per byte (test `t64`:
  `ScrollCRC == RepaintCRC`).
- **I2 — chi tocca pixel dichiara il danno.** Il danno è la verità sul
  trasferimento, mai dedotto "a occhio" da `Dirty`.
- **I3 — il danno copre lo sbordo.** L'inchiostro può uscire dalla cella
  (Powerline, glifi alti): il danno si espande di 1 cella, con clipping.
- **I4 — `PRESENT` senza `FLUSH` = schermo nero.** Dopo ogni `PRESENT`/
  resize si trasferisce full-screen.
- **I5 — scroll a shift solo se lo sfondo è riga-invariante** (`bg_rows_equal`).

## Cosa non cambia

Modello a celle (`Grid`), decoder UTF-8, font, protocollo `/dev/console`,
fallback VGA testuale, colori `0xRRGGBBAA`, contratto "dopo un `PRESENT`
serve un `FLUSH`".

## Test

- `t63` (modeset 1920×1088 → 128×36 → 1920×1088, testo conservato),
  `t64` (CRC shift == repaint, `first_bad_row=None`).
- Unit test host in `libs/term` (pack/unpack flush, `copy_from_rect`,
  `shift_rows_up`, `draw_ink_solo_inchiostro`).
- Gate: 6 righe PASS, zero `FAIL/PANIC/FAULT`.

## Misure (TCG, `FB_WINDOW=1`)

| Operazione | Prima | Dopo |
|---|---|---|
| `hexdump /bg.bmp` (5,2 MB) | ~218 s | ~59 s (3,7×) |
| Render cicli | 9.535 | ~700 (12,4×) |
| Byte per tasto | ~424 KB | ~10 KB (98% in meno) |
| Quota di disegno | ~100% | ~23% dei cicli |

## Fuori scope

Scroll incrementale con shift dei pixel framebuffer per sfondo riga-variante,
batching del present oltre il già implementato, e qualsiasi cosa richieda
virgl/blob/scanout-panning.
