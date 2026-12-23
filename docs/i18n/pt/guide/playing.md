# Reproduzir e pré-visualizar

Quando você usa o openmule pelo navegador, pode ver e ouvir sem baixar o arquivo no seu aparelho. No
computador onde estão os arquivos, o aplicativo os abre com os seus programas de sempre.

## Vídeos e música

Escolha **Reproduzir** em um arquivo de **Biblioteca** ou de **Transferências**. Funciona enquanto ele é
baixado: ative *Em ordem, para pré-visualização* para que o começo chegue primeiro.

- O que o seu navegador sabe reproduzir é enviado como está. O resto (AVI, WMV, MKV com som AC-3 ou
  DTS…) é convertido na hora com o `ffmpeg`. A imagem do Docker já o inclui; com o serviço, instale-o de
  modo que fique no `PATH`.
- Converter só o som é leve. Converter a imagem pede um processador razoavelmente rápido.
- Arquivos com mais de dez minutos continuam de onde você parou naquele navegador, e o próximo episódio
  ou música da pasta começa sozinho.
- Se houver várias faixas de áudio, você pode escolher qual.

## Legendas

O player oferece as legendas de texto que vêm dentro do vídeo, e os arquivos `.srt` e `.vtt` ao lado dele
com o mesmo nome (`Film.srt`, `Film.es.srt`). Legendas em imagem, como as de DVD e Blu-ray, não são
mostradas.

## Outros arquivos

**Pré-visualizar** mostra imagens, PDFs, texto e os nomes que há dentro de arquivos ZIP e RAR. Os detalhes de
um vídeo mostram alguns quadros, a resolução e os idiomas do som e das legendas.

Para ver na TV ou no VLC, use um link temporário: veja
[Biblioteca e compartilhamento](library.md).

Um token de acesso que só pode ver não consegue abrir arquivos.
