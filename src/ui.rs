use std::{
    borrow::Cow,
    sync::atomic::{AtomicBool, Ordering},
};
static ENGLISH: AtomicBool = AtomicBool::new(true);
pub fn set_english(value: bool) {
    ENGLISH.store(value, Ordering::Relaxed);
}
pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}
pub fn wide(s: &str) -> Vec<u16> {
    super::wide(&tr(s))
}
pub fn tr(s: &str) -> Cow<'_, str> {
    if !english() {
        return Cow::Borrowed(s);
    }
    let translated = match s {
        "Ara" => "Buscar",
        "Yeni klasör" => "Nueva carpeta",
        "Kişiselleştir" => "Personalizar",
        "Diğer seçenekler" => "Más opciones",
        "Hava efektleri" => "Efectos del tiempo",
        "Oto" => "Auto",
        "Kar" => "Nieve",
        "Yaprak" => "Hojas",
        "Yağmur" => "Lluvia",
        "Hız" => "Velocidad",
        "Yoğunluk" => "Cantidad",
        "Hava ayarları" => "Ajustes del tiempo",
        "Dosya Gezgini" => "Archivos",
        "Arke ile aç" => "Abrir con Arke",
        "Ayarlar" => "Ajustes",
        "Sonuçlar" => "Resultados",
        "İnternet bağlı" => "Conectado a internet",
        "İnternet bağlantısı yok" => "Sin conexión a internet",
        "Ağ bağlantısı" => "Conexión de red",
        "Mobil ağ" => "Red móvil",
        "Diğer" => "Otros",
        "Sınırlı erişim" => "Acceso limitado",
        "Yalnızca yerel ağ" => "Solo red local",
        "Ağ ayarları" => "Ajustes de red",
        "Wi-Fi ayarları" => "Ajustes de Wi-Fi",
        "Alt çubuk" => "Barra de tareas",
        "Alt çubuk görünümünü seç" => "Elige el aspecto de la barra de tareas",
        "Genel" => "General",
        "Yazılım güncelleme" => "Actualizaciones",
        "Alt+Tab" => "Alt+Tab",
        "Aynı uygulamanın pencerelerini grupla" => "Agrupar las ventanas de cada aplicación",
        "Yalnızca etkin monitör" => "Solo el monitor activo",
        "Yuvarlak köşeler" => "Esquinas redondeadas",
        "Sade Alt+Tab teması" => "Alt+Tab sencillo",
        "Mac tarzı Dock" => "Dock como el de Mac",
        "Windows (mevcut)" => "Windows (actual)",
        "Windows Update'i aç" => "Abrir Windows Update",
        "Windows güncellemelerini denetle ve yükleme seçeneklerini yönet." => {
            "Busca actualizaciones de Windows y elige cómo se instalan."
        }
        "Denetleme ve yükleme Windows Ayarları üzerinden yapılır." => {
            "Se buscan e instalan desde Configuración de Windows."
        }
        "Bilgisayarı kapat" => "Apagar",
        "Yeniden başlat" => "Reiniciar",
        "Güç" => "Energía",
        "Bilgisayar kapatılsın mı? Açık çalışmalarınızı kaydedin." => {
            "¿Apagar el equipo? Guarda antes lo que tengas abierto."
        }
        "Bilgisayar yeniden başlatılsın mı? Açık çalışmalarınızı kaydedin." => {
            "¿Reiniciar el equipo? Guarda antes lo que tengas abierto."
        }
        "Başlat" => "Inicio",
        "Başlangıç" => "Arranque",
        "Başlangıç uygulamaları" => "Aplicaciones de arranque",
        "İşlemler" => "Procesos",
        "Performans" => "Rendimiento",
        "Ayrıntılar" => "Detalles",
        "Hizmetler" => "Servicios",
        "Windows hizmetleri" => "Servicios de Windows",
        "Ad" => "Nombre",
        "Bellek" => "Memoria",
        "G/Ç" => "E/S",
        "Ağ" => "Red",
        "İşlemlerde ara…" => "Buscar procesos…",
        "Görev Yöneticisi" => "Administrador de tareas",
        "Görevi sonlandır" => "Finalizar tarea",
        "Uygulama ara" => "Buscar aplicaciones",
        "Uygulama ve dosya ara" => "Buscar aplicaciones y archivos",
        "Uygulama, dosya ve klasörleri arayın" => "Buscar aplicaciones, archivos y carpetas",
        "Tüm uygulamalar için aramaya yaz" => "Escribe para buscar en todas",
        "Sabitlenenler" => "Ancladas",
        "Pencerelerde ara…" => "Buscar ventanas…",
        "Pencere" => "Ventana",
        "Pencereyi göster" => "Mostrar la ventana",
        "Pencereyi kapat" => "Cerrar la ventana",
        "Simge durumuna küçült" => "Minimizar",
        "Seçili pencereyi küçült" => "Minimizar la ventana elegida",
        "Seçili pencereyi kapat" => "Cerrar la ventana elegida",
        "Küçültüldü" => "Minimizada",
        "Yanıt yok" => "No responde",
        "Zorla kapat" => "Forzar el cierre",
        "Yenile" => "Actualizar",
        "Masaüstü ayarları" => "Ajustes del escritorio",
        "Tümünü seç" => "Seleccionar todo",
        "Seçilenlerin yollarını kopyala" => "Copiar las rutas elegidas",
        "Geri dönüşüm kutusuna taşı" => "Mover a la papelera",
        "Masaüstü" => "Escritorio",
        "İndirilenler" => "Descargas",
        "Belgeler" => "Documentos",
        "Resimler" => "Imágenes",
        "Müzik" => "Música",
        "Videolar" => "Vídeos",
        "Not Defteri" => "Bloc de notas",
        "Hesap Makinesi" => "Calculadora",
        "Ses denetimi" => "Control de volumen",
        "Ses çıkışı" => "Salida de sonido",
        "Uygulama sesleri" => "Volumen de las aplicaciones",
        "Şu anda ses kullanan uygulama yok" => "Ninguna aplicación está sonando",
        "Şimdi çalıyor" => "Sonando ahora",
        "Medya oturumu yok" => "No suena nada",
        "Görüntü" => "Captura",
        "Vídeo" => "Vídeo",
        "Süre" => "Duración",
        "Geri sayım" => "Cuenta atrás",
        "Sınırsız" => "Sin límite",
        "■ Kaydı durdur" => "■ Parar la grabación",
        "Ekran kaydı sürüyor" => "Grabando la pantalla",
        "15 saniye" => "15 segundos",
        "30 saniye" => "30 segundos",
        "60 saniye" => "60 segundos",
        "3 saniye" => "3 segundos",
        "5 saniye" => "5 segundos",
        "10 saniye" => "10 segundos",
        "5 dakika" => "5 minutos",
        "Kapalı" => "No",
        "Ekran alıntısı kaydedildi" => "Captura guardada",
        "Video kaydedildi" => "Vídeo guardado",
        "Klasörde aç" => "Abrir la carpeta",
        "Dosya yolunu kopyala" => "Copiar la ruta",
        "Görüntüyü kopyala" => "Copiar la imagen",
        "Farklı kaydet" => "Guardar como",
        "Bildirimi kapat" => "Cerrar el aviso",
        "Panoya kopyalandı" => "Copiado al portapapeles",
        "Ekran alıntısını farklı kaydet" => "Guardar la captura como",
        "Ekran kaydı başlatılamadı. FFmpeg kurulumunu ve Video klasörü erişimini kontrol edin." => {
            "No se ha podido grabar. Comprueba FFmpeg y el acceso a la carpeta Vídeos."
        }
        "Hava durumu" => "El tiempo",
        "Güneşli" => "Soleado",
        "Bulutlu" => "Nublado",
        "Sisli" => "Niebla",
        "Fırtınalı" => "Tormenta",
        "Karlı" => "Nieve",
        "Yağmurlu" => "Lluvia",
        "Çevrimdışı" => "Sin conexión",
        "Yükleniyor…" => "Cargando…",
        "Ocak" => "Enero",
        "Şubat" => "Febrero",
        "Mart" => "Marzo",
        "Nisan" => "Abril",
        "Mayıs" => "Mayo",
        "Haziran" => "Junio",
        "Temmuz" => "Julio",
        "Ağustos" => "Agosto",
        "Eylül" => "Septiembre",
        "Ekim" => "Octubre",
        "Kasım" => "Noviembre",
        "Aralık" => "Diciembre",
        "Pzt" => "Lun",
        "Sal" => "Mar",
        "Çar" => "Mié",
        "Per" => "Jue",
        "Cum" => "Vie",
        "Cmt" => "Sáb",
        "Paz" => "Dom",
        "Bugün" => "Hoy",
        "Sağ tık · seçenekler" => "Botón derecho: opciones",
        _ => {
            let mut out = s.to_string();
            for (a, b) in [
                ("Arka plan işlemleri (", "Procesos en segundo plano ("),
                ("Uygulamalar (", "Aplicaciones ("),
                ("Açılma gecikmesi · ", "Espera al abrir · "),
                ("Başlangıç · ", "Arranque · "),
                ("Bugün · ", "Hoy · "),
                ("Bellek  %", "Memoria  %"),
                (" MB/sn", " MB/s"),
                (" işlemi sonlandırılsın mı?", " ¿finalizar este proceso?"),
                (
                    " zorla sonlandırılsın mı? Kaydedilmemiş veriler kaybolabilir.",
                    " ¿forzar el cierre? Se perderá lo que no esté guardado.",
                ),
                (
                    " açılamadı. Uygulama veya dosya taşınmış olabilir.",
                    " no se ha podido abrir. Puede que se haya movido.",
                ),
                (" · eski", " · sin actualizar"),
                ("Geri · ", "Cuenta atrás · "),
                ("Çekim başlıyor · ", "Captura en · "),
                (" İptal", " Cancelar"),
                (" sn", " s"),
            ] {
                out = out.replace(a, b);
            }
            for month in [
                "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül",
                "Ekim", "Kasım", "Aralık",
            ] {
                if let Some(rest) = out.strip_prefix(month) {
                    if rest.starts_with(' ') {
                        out = format!("{}{}", tr(month), rest);
                        break;
                    }
                }
            }
            if let Some(n) = out.strip_suffix(" pencere") {
                if n.parse::<usize>().is_ok() {
                    out = format!("{n} ventanas");
                }
            }
            if let Some(n) = out.strip_prefix("Süre · ") {
                out = format!("Duración · {n}");
            }
            return if out == s {
                Cow::Borrowed(s)
            } else {
                Cow::Owned(out)
            };
        }
    };
    Cow::Borrowed(translated)
}
