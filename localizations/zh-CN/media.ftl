lib-section-all = 全部
lib-section-symbols = 元件
lib-section-media =
    { $n ->
        [0] 媒体
       *[other] 媒体 ({ $n })
    }
media-videos = 视频
media-images = 图片
media-none-selected = 未选择图片或视频
media-about-image = 图片，{ $width } × { $height }
media-about-video = 视频，{ $width } × { $height }，{ $n } 帧
media-empty = 还没有图片、视频或声音
media-empty-hint = 导入它们或将它们拖放到窗口中，然后拖到时间轴上。
media-drag-hint = 拖到时间轴的图层上，或拖到图层下方的空行以新建图层。
media-import = 将图片、视频和声音导入库
media-place-here = 放在播放头处
media-place-new-layer = 放在新图层上
media-delete = 从库中删除
media-delete-step = 从库中删除
media-cannot-delete = 无法删除：{ $error }
media-import-step = 导入到库
media-place-step = 放到时间轴上
media-cannot-place = 无法放置：{ $error }
media-cannot-trim = 剪辑不能从那里开始：有关键帧挡住，或视频没有更早的帧
media-reading = 正在读取 { $name }...
media-in-library = { $name } 已在库中：将它拖到时间轴上
media-error = 无法导入 { $name }：{ $error }
media-too-large = 文件太大，无法作为图片
media-leave-symbol = 退出元件后才能导入图片和视频
video-in-library = { $name } 已作为 { $n } 帧放入库中：将它拖到时间轴上
video-to-library = 仅添加到库
video-to-library-tip = 将视频保留在库中并自己拖到时间轴上，而不是放在播放头处的新图层上。
video-note-library = 视频会放入库中。将它拖到时间轴的图层上，或拖到图层下方以新建图层，然后在上面绘制。它会连同声音播放，并随动画一起导出。
media-about-sound = 含 { $seconds } 秒声音
video-sound-left-out = 未导入声音：{ $why }
media-audio = 音频
media-about-audio = 声音，{ $seconds } 秒
media-cannot-move-sound = 无法移动声音：{ $error }
media-replace = 替换图像为…
