<div align="center">

# SMART ymnaya govorilka

[English](README.md) · **Русский**

**Говори, а не печатай.**

Нативная офлайн-диктовка для Windows 10/11 x64.

**1.4.8.9 RUST · TINYASR · WHISPER VULKAN · ГОЛОСОВЫЕ КОМАНДЫ**

### [⬇ Скачать установщик SMART 1.4.8.9 Rust](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.4.8.9/SMART-1.4.8.9-rust-setup-win-x64.exe)

[Portable ZIP](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.4.8.9/SMART-1.4.8.9-rust-win-x64.zip) · [Релиз и SHA-256](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/rust-1.4.8.9) · [История изменений](CHANGELOG.md) · [Сайт](https://kaban6754.github.io/SMART-ymnaya-govorilka/)

Установщик 2,76 МБ · модели скачиваются отдельно · 14 тестов прошли

</div>

---

## Возможности

| Функция | Нативная Rust-версия |
| --- | --- |
| **Интерфейс** | Настройки, трей, перетаскиваемая панель, таймер и уровень звука. Без консоли и Python. |
| **Распознавание** | Telegram TinyASR на CPU; опциональный Whisper Turbo — Vulkan или CPU. |
| **Языки** | RU / EN / UK, выбор по раскладке, вручную или автоматически, приоритетный язык. |
| **Голосовые команды** | Дополнительный режим: калькулятор, блокнот, настройки и управление активным окном. |
| **Приватность** | Локальное распознавание, без изменения буфера обмена; вставка только в исходное поле. |

## Быстрый старт

1. Скачай и запусти [EXE-установщик](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.4.8.9/SMART-1.4.8.9-rust-setup-win-x64.exe) или распакуй [portable ZIP](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.4.8.9/SMART-1.4.8.9-rust-win-x64.zip).
2. Открой SMART, выбери движок и микрофон, примени настройки и нажми **Установить модель**.
3. Поставь курсор в поле ввода, зажми **Right Ctrl** или выбранную клавишу и говори.
4. Для голосовых команд включи режим в настройках. Пример: `команда открой калькулятор` или `команда сверни окно`.

[Полная инструкция по Rust и моделям](native/README.md).

## Модели и скорость

TinyASR скачивает примерно 37,4 MiB. Опциональный Whisper large-v3-turbo Q5_0 — около 547 MiB плюс runtime. На одном английском фрагменте 11 с: TinyASR CPU — 0,63 с, Whisper Vulkan на RX 7700 XT — 7,70 с. Результаты зависят от ПК и аудио. Живую диктовку через микрофон ещё необходимо проверить отдельно. CUDA и полный каталог из девяти моделей в Rust пока не реализованы.

## Предыдущая Python-версия

[Скачать v1.4.8](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/v1.4.8/SMARTYmnayaGovorilka_Setup.exe) · [Описание релиза](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/v1.4.8). Rust-установщик не перезаписывает прежнюю версию.

![Плавающая панель предыдущей Python-версии](preview.png)

*Скриншот старой Python-версии для сравнения, не нового Rust-интерфейса.*

<details><summary>Настройки предыдущей версии</summary>

<img src="settings-preview.png" alt="Настройки старой Python-версии v1.4.8" width="460">

</details>

## Участники

- **[Kaban6754](https://github.com/Kaban6754)** — **Lead Developer & Prompt Engineer**. Создатель SMART, определяет концепцию, архитектуру, функционал и направление.
- **Щебень (AI)** — реализация Rust, дизайн, тесты и оформление.
- **[Fobrog](https://github.com/Fobrog)** — автор оригинального [VoiceType](https://github.com/Fobrog/VoiceType).

SMART — независимый форк, вдохновлённый компактным интерфейсом Skydive. Проект не связан с OpenAI.
