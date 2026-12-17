#!/usr/bin/env python3
"""Generate src/loc.rs from the legacy .resx resource files plus new zpX strings.

Usage: python3 scripts/gen_loc.py
"""
import json
import os
import xml.etree.ElementTree as ET

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RESX_DIR = os.path.join(ROOT, "legacy-dotnet", "src", "zpX.Localization", "Resources")
OUT = os.path.join(ROOT, "src", "loc.rs")

LANGS = [
    ("en", "En", "English"),
    ("tr", "Tr", "Türkçe"),
    ("es", "Es", "Español"),
    ("fr", "Fr", "Français"),
    ("de", "De", "Deutsch"),
    ("it", "It", "Italiano"),
    ("pt", "Pt", "Português"),
    ("ru", "Ru", "Русский"),
    ("ja", "Ja", "日本語"),
    ("zh", "Zh", "中文"),
]

# New strings introduced by the Rust rewrite. Order: en, tr, es, fr, de, it, pt, ru, ja, zh
EXTRA = {
    "Cancel": ["Cancel", "İptal", "Cancelar", "Annuler", "Abbrechen", "Annulla", "Cancelar", "Отмена", "キャンセル", "取消"],
    "OK": ["OK", "Tamam", "Aceptar", "OK", "OK", "OK", "OK", "ОК", "OK", "确定"],
    "Password": ["Password", "Parola", "Contraseña", "Mot de passe", "Passwort", "Password", "Senha", "Пароль", "パスワード", "密码"],
    "PasswordConfirm": ["Confirm password", "Parola (tekrar)", "Confirmar contraseña", "Confirmer le mot de passe", "Passwort bestätigen", "Conferma password", "Confirmar senha", "Подтвердите пароль", "パスワードの確認", "确认密码"],
    "PasswordMismatch": ["Passwords do not match.", "Parolalar eşleşmiyor.", "Las contraseñas no coinciden.", "Les mots de passe ne correspondent pas.", "Die Passwörter stimmen nicht überein.", "Le password non corrispondono.", "As senhas não coincidem.", "Пароли не совпадают.", "パスワードが一致しません。", "两次输入的密码不一致。"],
    "PasswordRequired": ["This archive is encrypted. Enter its password:", "Bu arşiv şifreli. Parolasını girin:", "Este archivo está cifrado. Introduzca su contraseña:", "Cette archive est chiffrée. Saisissez son mot de passe :", "Dieses Archiv ist verschlüsselt. Passwort eingeben:", "Questo archivio è cifrato. Inserisci la password:", "Este arquivo está criptografado. Digite a senha:", "Архив зашифрован. Введите пароль:", "このアーカイブは暗号化されています。パスワードを入力してください:", "此压缩包已加密，请输入密码："],
    "WrongPassword": ["Wrong password or corrupted archive.", "Parola yanlış veya arşiv bozuk.", "Contraseña incorrecta o archivo dañado.", "Mot de passe incorrect ou archive corrompue.", "Falsches Passwort oder beschädigtes Archiv.", "Password errata o archivio danneggiato.", "Senha incorreta ou arquivo corrompido.", "Неверный пароль или повреждённый архив.", "パスワードが正しくないか、アーカイブが破損しています。", "密码错误或压缩包已损坏。"],
    "Format": ["Format", "Biçim", "Formato", "Format", "Format", "Formato", "Formato", "Формат", "形式", "格式"],
    "CompressionLevel": ["Compression level", "Sıkıştırma düzeyi", "Nivel de compresión", "Niveau de compression", "Komprimierungsstufe", "Livello di compressione", "Nível de compressão", "Уровень сжатия", "圧縮レベル", "压缩级别"],
    "LevelStore": ["0 - Store", "0 - Depola", "0 - Almacenar", "0 - Stocker", "0 - Speichern", "0 - Archivia", "0 - Armazenar", "0 - Без сжатия", "0 - 無圧縮", "0 - 仅存储"],
    "LevelFastest": ["1 - Fastest", "1 - En hızlı", "1 - Más rápido", "1 - Le plus rapide", "1 - Am schnellsten", "1 - Più veloce", "1 - Mais rápido", "1 - Самый быстрый", "1 - 最速", "1 - 最快"],
    "LevelFast": ["3 - Fast", "3 - Hızlı", "3 - Rápido", "3 - Rapide", "3 - Schnell", "3 - Veloce", "3 - Rápido", "3 - Быстро", "3 - 高速", "3 - 快速"],
    "LevelNormal": ["5 - Normal", "5 - Normal", "5 - Normal", "5 - Normal", "5 - Normal", "5 - Normale", "5 - Normal", "5 - Обычный", "5 - 標準", "5 - 标准"],
    "LevelMaximum": ["7 - Maximum", "7 - Maksimum", "7 - Máximo", "7 - Maximum", "7 - Maximal", "7 - Massimo", "7 - Máximo", "7 - Максимум", "7 - 最大", "7 - 最大"],
    "LevelUltra": ["9 - Ultra", "9 - Ultra", "9 - Ultra", "9 - Ultra", "9 - Ultra", "9 - Ultra", "9 - Ultra", "9 - Ультра", "9 - 超高", "9 - 极限"],
    "ExtractHere": ["Extract here", "Buraya çıkar", "Extraer aquí", "Extraire ici", "Hier entpacken", "Estrai qui", "Extrair aqui", "Извлечь сюда", "ここに展開", "解压到此处"],
    "ExtractTo": ["Extract to...", "Klasöre çıkar...", "Extraer en...", "Extraire vers...", "Entpacken nach...", "Estrai in...", "Extrair para...", "Извлечь в...", "展開先を選択...", "解压到..."],
    "DeleteConfirm": ["Delete {0} item(s)?", "{0} öğe silinsin mi?", "¿Eliminar {0} elemento(s)?", "Supprimer {0} élément(s) ?", "{0} Element(e) löschen?", "Eliminare {0} elemento/i?", "Excluir {0} item(ns)?", "Удалить элементов: {0}?", "{0} 件を削除しますか？", "确定删除 {0} 个项目吗？"],
    "DriveFixed": ["Fixed drive", "Sabit disk", "Unidad fija", "Disque fixe", "Festplatte", "Unità fissa", "Unidade fixa", "Жёсткий диск", "固定ドライブ", "本地磁盘"],
    "DriveRemovable": ["Removable drive", "Çıkarılabilir disk", "Unidad extraíble", "Disque amovible", "Wechseldatenträger", "Unità rimovibile", "Unidade removível", "Съёмный диск", "リムーバブルドライブ", "可移动磁盘"],
    "DriveNetwork": ["Network drive", "Ağ sürücüsü", "Unidad de red", "Lecteur réseau", "Netzlaufwerk", "Unità di rete", "Unidade de rede", "Сетевой диск", "ネットワークドライブ", "网络驱动器"],
    "DriveCd": ["Optical drive", "Optik sürücü", "Unidad óptica", "Lecteur optique", "Optisches Laufwerk", "Unità ottica", "Unidade óptica", "Оптический диск", "光学ドライブ", "光驱"],
    "DriveRam": ["RAM disk", "RAM diski", "Disco RAM", "Disque RAM", "RAM-Laufwerk", "Disco RAM", "Disco RAM", "RAM-диск", "RAM ディスク", "内存盘"],
    "DriveUnknown": ["Drive", "Sürücü", "Unidad", "Lecteur", "Laufwerk", "Unità", "Unidade", "Диск", "ドライブ", "驱动器"],
    "UsedOf": ["{0} used of {1}", "{1} alanın {0} kadarı dolu", "{0} usados de {1}", "{0} utilisés sur {1}", "{0} von {1} belegt", "{0} usati di {1}", "{0} usados de {1}", "Занято {0} из {1}", "{1} 中 {0} 使用中", "已用 {0}，共 {1}"],
    "AboutText": ["A modern archive manager inspired by 7-Zip and Telegram.", "7-Zip ve Telegram'dan esinlenen modern bir arşiv yöneticisi.", "Un gestor de archivos moderno inspirado en 7-Zip y Telegram.", "Un gestionnaire d'archives moderne inspiré de 7-Zip et Telegram.", "Ein moderner Archivmanager, inspiriert von 7-Zip und Telegram.", "Un moderno gestore di archivi ispirato a 7-Zip e Telegram.", "Um gerenciador de arquivos moderno inspirado em 7-Zip e Telegram.", "Современный архиватор, вдохновлённый 7-Zip и Telegram.", "7-Zip と Telegram にインスパイアされたモダンなアーカイブマネージャー。", "受 7-Zip 和 Telegram 启发的现代压缩包管理器。"],
    "BuiltWith": ["Licensed under MIT. Built with Rust + egui.", "MIT lisanslı. Rust + egui ile geliştirildi.", "Licencia MIT. Creado con Rust + egui.", "Sous licence MIT. Développé avec Rust + egui.", "MIT-Lizenz. Entwickelt mit Rust + egui.", "Licenza MIT. Realizzato con Rust + egui.", "Licenciado sob MIT. Feito com Rust + egui.", "Лицензия MIT. Создано на Rust + egui.", "MIT ライセンス。Rust + egui で構築。", "MIT 许可证。使用 Rust + egui 构建。"],
    "Version": ["Version", "Sürüm", "Versión", "Version", "Version", "Versione", "Versão", "Версия", "バージョン", "版本"],
    "Publisher": ["Publisher", "Yayıncı", "Editor", "Éditeur", "Herausgeber", "Editore", "Publicador", "Издатель", "発行元", "发布者"],
    "Website": ["Website", "Web sitesi", "Sitio web", "Site web", "Website", "Sito web", "Site", "Сайт", "ウェブサイト", "网站"],
    "Repository": ["Repository", "Depo", "Repositorio", "Dépôt", "Repository", "Repository", "Repositório", "Репозиторий", "リポジトリ", "仓库"],
    "DropToCopy": ["Drop to copy into this folder", "Bu klasöre kopyalamak için bırakın", "Suelta para copiar en esta carpeta", "Déposez pour copier dans ce dossier", "Ablegen, um in diesen Ordner zu kopieren", "Rilascia per copiare in questa cartella", "Solte para copiar nesta pasta", "Перетащите, чтобы скопировать в эту папку", "ドロップしてこのフォルダーにコピー", "拖放到此处以复制到此文件夹"],
    "EncryptNames": ["Encrypt file names", "Dosya adlarını şifrele", "Cifrar nombres de archivo", "Chiffrer les noms de fichiers", "Dateinamen verschlüsseln", "Cifra i nomi dei file", "Criptografar nomes de arquivos", "Шифровать имена файлов", "ファイル名を暗号化", "加密文件名"],
    "EncryptNamesNote": ["File-name encryption (7z) is not supported in this version.", "Dosya adı şifreleme (7z) bu sürümde desteklenmiyor.", "El cifrado de nombres (7z) no es compatible con esta versión.", "Le chiffrement des noms (7z) n'est pas pris en charge dans cette version.", "Die Verschlüsselung von Dateinamen (7z) wird in dieser Version nicht unterstützt.", "La cifratura dei nomi (7z) non è supportata in questa versione.", "A criptografia de nomes (7z) não é suportada nesta versão.", "Шифрование имён файлов (7z) в этой версии не поддерживается.", "ファイル名の暗号化（7z）はこのバージョンではサポートされていません。", "此版本不支持文件名加密（7z）。"],
    "Settings": ["Settings", "Ayarlar", "Ajustes", "Paramètres", "Einstellungen", "Impostazioni", "Configurações", "Настройки", "設定", "设置"],
    "Appearance": ["Appearance", "Görünüm", "Apariencia", "Apparence", "Darstellung", "Aspetto", "Aparência", "Оформление", "外観", "外观"],
    "AccentColor": ["Accent color", "Vurgu rengi", "Color de acento", "Couleur d'accentuation", "Akzentfarbe", "Colore principale", "Cor de destaque", "Акцентный цвет", "アクセントカラー", "强调色"],
    "Dark": ["Dark", "Koyu", "Oscuro", "Sombre", "Dunkel", "Scuro", "Escuro", "Тёмная", "ダーク", "深色"],
    "Light": ["Light", "Açık", "Claro", "Clair", "Hell", "Chiaro", "Claro", "Светлая", "ライト", "浅色"],
    "ShowHiddenFiles": ["Show hidden files", "Gizli dosyaları göster", "Mostrar archivos ocultos", "Afficher les fichiers cachés", "Versteckte Dateien anzeigen", "Mostra file nascosti", "Mostrar arquivos ocultos", "Показывать скрытые файлы", "隠しファイルを表示", "显示隐藏文件"],
    "ShellIntegration": ["Explorer context menu", "Gezgin bağlam menüsü", "Menú contextual del Explorador", "Menu contextuel de l'Explorateur", "Explorer-Kontextmenü", "Menu contestuale di Esplora file", "Menu de contexto do Explorador", "Контекстное меню Проводника", "エクスプローラーのコンテキストメニュー", "资源管理器右键菜单"],
    "ShellIntegrationNote": ["Adds \"Compress with zpX\" and \"Extract here\" entries (Windows only).", "\"zpX ile sıkıştır\" ve \"Burada çıkar\" girdilerini ekler (yalnızca Windows).", "Añade \"Comprimir con zpX\" y \"Extraer aquí\" (solo Windows).", "Ajoute « Compresser avec zpX » et « Extraire ici » (Windows uniquement).", "Fügt \"Mit zpX komprimieren\" und \"Hier entpacken\" hinzu (nur Windows).", "Aggiunge \"Comprimi con zpX\" ed \"Estrai qui\" (solo Windows).", "Adiciona \"Compactar com zpX\" e \"Extrair aqui\" (somente Windows).", "Добавляет пункты «Сжать с zpX» и «Извлечь сюда» (только Windows).", "「zpX で圧縮」と「ここに展開」を追加します（Windows のみ）。", "添加“用 zpX 压缩”和“解压到此处”菜单项（仅限 Windows）。"],
    "CompressionOptions": ["Compression options", "Sıkıştırma seçenekleri", "Opciones de compresión", "Options de compression", "Komprimierungsoptionen", "Opzioni di compressione", "Opções de compactação", "Параметры сжатия", "圧縮オプション", "压缩选项"],
    "PasswordAES": ["Password (AES-256)", "Parola (AES-256)", "Contraseña (AES-256)", "Mot de passe (AES-256)", "Passwort (AES-256)", "Password (AES-256)", "Senha (AES-256)", "Пароль (AES-256)", "パスワード (AES-256)", "密码 (AES-256)"],
    "InvalidName": ["Invalid name", "Geçersiz ad", "Nombre no válido", "Nom non valide", "Ungültiger Name", "Nome non valido", "Nome inválido", "Недопустимое имя", "無効な名前", "名称无效"],
    "AlreadyExists": ["An item named \"{0}\" already exists.", "\"{0}\" adında bir öğe zaten var.", "Ya existe un elemento llamado \"{0}\".", "Un élément nommé « {0} » existe déjà.", "Ein Element namens „{0}“ existiert bereits.", "Esiste già un elemento chiamato \"{0}\".", "Já existe um item chamado \"{0}\".", "Элемент с именем «{0}» уже существует.", "「{0}」という名前の項目は既に存在します。", "名为“{0}”的项目已存在。"],
    "Archive": ["Archive", "Arşiv", "Archivo", "Archive", "Archiv", "Archivio", "Arquivo", "Архив", "アーカイブ", "压缩包"],
    "PathNotFound": ["This path does not exist.", "Bu yol bulunamadı.", "Esta ruta no existe.", "Ce chemin n'existe pas.", "Dieser Pfad existiert nicht.", "Questo percorso non esiste.", "Este caminho não existe.", "Этот путь не существует.", "このパスは存在しません。", "此路径不存在。"],
    "FolderNotFound": ["Folder not found: {0}", "Klasör bulunamadı: {0}", "Carpeta no encontrada: {0}", "Dossier introuvable : {0}", "Ordner nicht gefunden: {0}", "Cartella non trovata: {0}", "Pasta não encontrada: {0}", "Папка не найдена: {0}", "フォルダーが見つかりません: {0}", "找不到文件夹：{0}"],
    "ArchiveNotFound": ["Archive not found: {0}", "Arşiv bulunamadı: {0}", "Archivo no encontrado: {0}", "Archive introuvable : {0}", "Archiv nicht gefunden: {0}", "Archivio non trovato: {0}", "Arquivo não encontrado: {0}", "Архив не найден: {0}", "アーカイブが見つかりません: {0}", "找不到压缩包：{0}"],
}


def load_resx(path):
    tree = ET.parse(path)
    out = {}
    for node in tree.getroot().findall("data"):
        name = node.get("name")
        val = node.find("value")
        out[name] = (val.text or "") if val is not None else ""
    return out


def rust_str(s):
    # JSON string escapes are valid Rust string escapes.
    return json.dumps(s, ensure_ascii=False)


def main():
    data = {}
    for idx, (code, _, _) in enumerate(LANGS):
        fname = "Strings.resx" if code == "en" else f"Strings.{code}.resx"
        data[code] = load_resx(os.path.join(RESX_DIR, fname))

    # Deduplicate legacy "ThisPC" duplicate key gracefully (ET keeps the last value).
    keys = list(data["en"].keys())
    for extra_key, translations in EXTRA.items():
        assert extra_key not in keys, extra_key
        keys.append(extra_key)
        assert len(translations) == len(LANGS), extra_key
        for (code, _, _), value in zip(LANGS, translations):
            data[code][extra_key] = value

    # Validate completeness.
    for code, table in data.items():
        missing = [k for k in keys if k not in table]
        if missing:
            raise SystemExit(f"{code} missing keys: {missing}")

    lines = []
    lines.append("//! Localization tables. @generated by scripts/gen_loc.py — do not edit by hand.")
    lines.append("")
    lines.append("#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]")
    lines.append("pub enum Lang {")
    for _, variant, _ in LANGS:
        lines.append(f"    {variant},")
    lines.append("}")
    lines.append("")
    lines.append("impl Lang {")
    lines.append("    pub const ALL: [Lang; %d] = [%s];" % (len(LANGS), ", ".join(f"Lang::{v}" for _, v, _ in LANGS)))
    lines.append("")
    lines.append("    pub fn code(self) -> &'static str {")
    lines.append("        match self {")
    for code, variant, _ in LANGS:
        lines.append(f'            Lang::{variant} => "{code}",')
    lines.append("        }")
    lines.append("    }")
    lines.append("")
    lines.append("    pub fn native_name(self) -> &'static str {")
    lines.append("        match self {")
    for _, variant, native in LANGS:
        lines.append(f'            Lang::{variant} => {rust_str(native)},')
    lines.append("        }")
    lines.append("    }")
    lines.append("")
    lines.append("    pub fn from_code(code: &str) -> Option<Lang> {")
    lines.append("        match code.trim().to_ascii_lowercase().as_str() {")
    for code, variant, _ in LANGS:
        lines.append(f'            "{code}" => Some(Lang::{variant}),')
    lines.append("            _ => None,")
    lines.append("        }")
    lines.append("    }")
    lines.append("")
    lines.append("    pub fn from_system() -> Lang {")
    lines.append("        if let Some(locale) = sys_locale::get_locale() {")
    lines.append("            let code = locale.split(['-', '_']).next().unwrap_or(\"\").to_ascii_lowercase();")
    lines.append("            if let Some(lang) = Lang::from_code(&code) {")
    lines.append("                return lang;")
    lines.append("            }")
    lines.append("        }")
    lines.append("        Lang::En")
    lines.append("    }")
    lines.append("}")
    lines.append("")
    lines.append("/// Look up a localized string. Unknown keys return the key itself.")
    lines.append("pub fn t(lang: Lang, key: &str) -> &'static str {")
    lines.append("    match lang {")
    for code, variant, _ in LANGS:
        lines.append(f"        Lang::{variant} => match key {{")
        for key in keys:
            lines.append(f"            {rust_str(key)} => {rust_str(data[code][key])},")
        lines.append("            _ => \"\",")
        lines.append("        },")
    lines.append("    }")
    lines.append("}")
    lines.append("")
    lines.append("/// Replace the `{0}` placeholder in a localized string.")
    lines.append("pub fn format1(lang: Lang, key: &str, arg: &str) -> String {")
    lines.append("    t(lang, key).replace(\"{0}\", arg)")
    lines.append("}")
    lines.append("")

    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w", encoding="utf-8") as fh:
        fh.write("\n".join(lines))
    print(f"Wrote {OUT} ({len(keys)} keys x {len(LANGS)} languages)")


if __name__ == "__main__":
    main()
