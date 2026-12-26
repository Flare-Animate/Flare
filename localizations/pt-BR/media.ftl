lib-section-all = Tudo
lib-section-symbols = Símbolos
lib-section-media =
    { $n ->
        [0] Mídia
       *[other] Mídia ({ $n })
    }
media-videos = Vídeos
media-images = Imagens
media-none-selected = Nenhuma imagem ou vídeo selecionado
media-about-image = Imagem, { $width } × { $height }
media-about-video =
    { $n ->
        [one] Vídeo, { $width } × { $height }, { $n } quadro
       *[other] Vídeo, { $width } × { $height }, { $n } quadros
    }
media-empty = Ainda não há imagens, vídeos nem sons
media-empty-hint = Importe-os ou solte-os na janela e depois arraste-os para a linha do tempo.
media-drag-hint = Arraste para uma camada da linha do tempo, ou para a linha vazia abaixo das camadas para criar uma nova.
media-import = Importar imagens, vídeos e sons para a biblioteca
media-place-here = Colocar na agulha de reprodução
media-place-new-layer = Colocar em uma nova camada
media-delete = Excluir da biblioteca
media-delete-step = Excluir da biblioteca
media-cannot-delete = Não é possível excluir: { $error }
media-import-step = Importar para a biblioteca
media-place-step = Colocar na linha do tempo
media-cannot-place = Não é possível colocar: { $error }
media-cannot-trim = O clipe não pode começar ali: há um quadro-chave no caminho, ou o vídeo não tem um quadro anterior
media-reading = Lendo { $name }...
media-in-library = { $name } está na biblioteca: arraste-o para a linha do tempo
media-error = Não é possível importar { $name }: { $error }
media-too-large = o arquivo é grande demais para uma imagem
media-leave-symbol = Saia do símbolo para trazer imagens e vídeos
video-in-library =
    { $n ->
        [one] { $name } está na biblioteca como { $n } quadro: arraste-o para a linha do tempo
       *[other] { $name } está na biblioteca como { $n } quadros: arraste-o para a linha do tempo
    }
video-to-library = Adicionar só à biblioteca
video-to-library-tip = Mantenha o vídeo na biblioteca e arraste-o você mesmo para a linha do tempo, em vez de colocá-lo em uma nova camada na agulha de reprodução.
video-note-library = O vídeo vai para a biblioteca. Arraste-o para uma camada da linha do tempo, ou abaixo das camadas para uma nova, e desenhe por cima. Ele toca com o som e é exportado com a animação.
media-about-sound = com { $seconds } s de som
video-sound-left-out = O som foi deixado de fora: { $why }
media-audio = Áudio
media-about-audio = Som, { $seconds } s
media-cannot-move-sound = Não é possível mover o som: { $error }
media-replace = Substituir imagem por…
