<div align="center">

# 🎙️ SMART ymnaya govorilka

[English](README.md) · **Русский**

### Fast, offline voice typing into Windows input fields
### Быстрый офлайн-голосовой ввод в Windows

**Говори, а не печатай.**

Локальный голосовой ввод для Windows — нажал клавишу, сказал, отпустил.
Текст появляется в твоём активном приложении.

[![Windows](https://img.shields.io/badge/WINDOWS-10%20%2F%2011%20X64-0078D6?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/rust-1.5.0)
[![Rust Release](https://img.shields.io/badge/RUST-1.5.0-6366F1?style=for-the-badge&logo=rust&logoColor=white)](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/rust-1.5.0)
[![Downloads](https://img.shields.io/github/downloads/Kaban6754/SMART-ymnaya-govorilka/total?style=for-the-badge&color=10B981)](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases)
[![GPU](https://img.shields.io/badge/ENGINE-TINYASR%20CPU%20%7C%20WHISPER%20VULKAN-F59E0B?style=for-the-badge)](https://github.com/Kaban6754/SMART-ymnaya-govorilka/tree/main/native)
[![Privacy](https://img.shields.io/badge/PRIVACY-LOCAL%20RECOGNITION-22C55E?style=for-the-badge)](#приватность)

### [⬇ Скачать SMART 1.5.0 — тёмный установщик](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.5.0.1/SMART-1.5.0.1-rust-setup-win-x64.exe)

[Ревизия установщика и SHA-256](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/rust-1.5.0.1) · ~42 МБ · проверено на двух Windows VM · [Portable ZIP](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.5.0/SMART-1.5.0.0-rust-win-x64.zip) · [Ченджлог](CHANGELOG.md).

**Предыдущая Python-версия:** [установщик v1.4.8](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/v1.4.8/SMARTYmnayaGovorilka_Setup.exe) (91,1 МБ) сохранён отдельно.

[Возможности](#возможности) · [Быстрый старт](#быстрый-старт) · [Настройки](#настройки) · [Участники](#участники)

![Интерфейс SMART 1.5.0](docs/1.5.0/general.png)

*Реальный скриншот релиза SMART 1.5.0.*

</div>

---

**Предыдущая Rust-версия:** [PHOENIX 1.4.9.0](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/rust-1.4.9.0).

## Что нового в 1.5.0

- **Быстрее повторные фразы:** TinyASR держит модель в памяти; медиана 0,34 с вместо 0,62 с на одинаковых тестовых записях Windows CI.
- **Новый интерфейс:** General, Output, History и Labs; удержание, переключение и двойное нажатие своей клавиши.
- **Локальная история и профили приложений:** история выключена по умолчанию, доступны срок хранения и подстановки.
- **Проверка на виртуалках:** реальный интерфейс, виртуальный микрофон, распознавание, вставка, отмена и автоязык на Windows Server 2022 и 2025.

## Тёмный установщик

![Тёмный установщик SMART](docs/installer-1.5.0.1/russian-welcome.png)

Ревизия 1.5.0.1 меняет только оформление установщика: внутри те же проверенные файлы SMART 1.5.0.

<details><summary>Дополнительные скриншоты настроек</summary>

![Вывод](docs/1.5.0/output.png)
![История](docs/1.5.0/history.png)
![Labs](docs/1.5.0/labs.png)

</details>

## Возможности

**Никаких больших окон во время диктовки.** Только компактная плавающая панель: волна голоса, таймер записи, состояние распознавания.

| | |
| --- | --- |
| **⌨️ Три языка, одна клавиша** | Раскладка активного окна определяет язык: RU — русский, EN — английский, UK — украинский. |
| **🎙️ Голос вместо клавиатуры** | Зажми правый Ctrl, произнеси фразу и отпусти — текст вставится в активное поле. |
| **⚡ AMD тоже в деле** | TinyASR на CPU, опциональный Whisper.cpp Vulkan для совместимых видеокарт. |
| **🔒 Локальное распознавание** | Запись не отправляется в облако. Интернет нужен для первой загрузки модели и runtime. |
| **🛠️ Твой рабочий процесс** | Настраиваемая горячая клавиша, запись по удержанию или переключению, выбор микрофона и модели, опциональные голосовые команды. |

### Ускорение распознавания

| Режим | Подходит для |
| --- | --- |
| **Авто** | Автоматический выбор подходящего GPU с переходом на CPU при ошибке. |
| **GPU Vulkan** | AMD Radeon, Intel и совместимые Vulkan-устройства. |
| **TinyASR CPU** | Лёгкая модель по умолчанию, без видеокарты. |
| **CPU** | Компьютеры без поддерживаемого GPU. |

Проверено на **AMD Radeon RX 7700 XT**: английский тестовый фрагмент длительностью 11 секунд распознан за 7,70 секунды на Whisper Vulkan; TinyASR CPU — за 0,63 с. Это результат одного теста, не гарантия скорости на любом ПК.

## Быстрый старт

Перед обновлением закрой предыдущую SMART. Настройки 1.5 хранятся отдельно, старые профили сохраняются. Установщик не подписан; проверь SHA-256.

**Рекомендуемый вариант — [установщик Windows 1.5.0 Rust](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.5.0.1/SMART-1.5.0.1-rust-setup-win-x64.exe).**

Запусти установщик, открой SMART, выбери микрофон и горячую клавишу и нажми **Сохранить**. TinyASR уже в установщике; Whisper скачивается отдельно.

**Запуск предыдущей Python-версии из исходников** (альтернатива):

1. Установи Python 3.11+ и скачай исходники этого форка.
2. Запусти `scripts/install_dev.bat` для подготовки окружения.
3. Открой **`Запустить SMART ymnaya govorilka.vbs`**.
4. Поставь курсор в поле ввода, зажми <kbd>Right Ctrl</kbd>, продиктуй фразу и отпусти.

Также можно начать запись нажатием на плавающую панель и завершить белой кнопкой остановки.

> Для AMD/Intel выбери **Авто** или **GPU Vulkan**. При первом запуске будут загружены runtime whisper.cpp и модель (large-v3-turbo Q5 ≈ 547 МБ). После каждой Vulkan-диктовки видеопамять освобождается.

## Настройки

<div align="center">

<img src="docs/1.5.0/output.png" alt="Реальный интерфейс настроек: горячие клавиши, микрофон, модели и язык" width="460">

*Реальные настройки вставки текста SMART 1.5.0.*

</div>

- Плавающую панель можно перемещать мышью.
- Правый клик открывает настройки и быстрые действия.
- Язык можно закрепить вручную либо автоматически определять по раскладке.
- В меню доступны выбор модели и режим работы GPU/CPU.

## Приватность

Аудио распознаётся локально. Vulkan использует временный WAV, автоматически удаляемый после распознавания. [Whisper.cpp Vulkan runtime](https://github.com/lemonade-sdk/whisper.cpp-rocm/releases/tag/v1.8.4) загружается с проверкой SHA-256. Установки VoiceType и Python SMART не меняются. В Rust пока нет CUDA, полного каталога моделей и встроенного обновления. CI проверяет хоткей, вставку Unicode и обычную/тихую речь RU/EN. Работа на конкретном физическом микрофоне может отличаться.

## Что нового в Rust

[Ченджлог](CHANGELOG.md) · [Нативные исходники и подробная инструкция](native/README.md).

## Участники

- **[Kaban6754](https://github.com/Kaban6754)** — **Lead Developer & Prompt Engineer**. Создатель SMART, определяет концепцию, архитектуру, функциональность и направление разработки.
- **Щебень (AI)** — дизайн панели, режим RU/EN по раскладке, GPU Vulkan, тесты и оформление.
- **[Fobrog](https://github.com/Fobrog)** — автор оригинального [VoiceType](https://github.com/Fobrog/VoiceType), на основе которого создан этот форк.

SMART — независимый форк, вдохновлённый компактным интерфейсом Skydive. Проект не связан с OpenAI и не использует его фирменные ресурсы.
