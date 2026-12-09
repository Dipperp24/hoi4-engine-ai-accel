# hoi4-rust-accel (`v1.5.0` — Linux & Windows)

Нативный ускоритель движка Clausewitz и нечитерный усилитель ИИ для **Hearts of Iron IV** (`Operation Postern v1.20.x`, 64-бит) в двух синхронизированных сборках:
- **Linux (`LD_PRELOAD`, нативный Rust):** `libhoi4_rust_accel.so` + лаунчер `launch_hoi4.sh`
- **Windows (`version.dll` прокси, C++20 MSVC x64 ABI):** `windows/dist/version.dll` (подробная инструкция: `windows/README_WINDOWS.md`)
- **Единый конфиг и живой лог для обеих ОС:** `hoi4_accel.ini` и автоматический `hoi4_accel.log` (либо переменные окружения `HOI4_ACCEL_*`).

### Ключевые гарантии
- **100% неинвазивно:** оригинальные бинарники игры (`hoi4` и `hoi4.exe`) и игровые файлы на диске не изменяются ни на один байт.
- **Без читов и нарушения баланса:** ускоритель не трогает `NMilitary` / `NProduction` / `NCountry` (правила боя и производства одинаковы для игрока и бота) и не рисует боту бесплатные заводы, танки или снаряжение. Все улучшения ИИ работают строго через решения ИИ, нативные MP-безопасные команды (`CMoveCommand`, `CAddConstructionCommand`) и веса стратегий.
- **Устойчивость к патчам HoI4 (`v1.5.0`):** встроенный авто-резолвер `NDefines::NAI` сам сканирует секцию `.text` при старте, калибрует типы `fp64`/`i32`/`f32` и находит все **104 параметра ИИ** по имени без привязки к фиксированным адресам `.data`/`.bss`.
- **Нулевые конфликты с модами:** работает прямо из `.so` / `version.dll` с ваниллой, всеми DLC, сохранениями и модами (*Road to 56, Kaiserreich/KaiserreduX, BlackICE, TNO, Millennium Dawn, The Fire Rises* и др.).
- **Версионность и быстрый откат:** в GitHub Releases доступны все версии (`v1.0.0` … `v1.5.0`), а любой модуль можно мгновенно отключить флагом `= 0` в `hoi4_accel.ini`.

---

## Быстрый запуск

### Windows
Скопируйте `version.dll` и `hoi4_accel.ini` из `windows/dist/` (или из архива релиза `hoi4-accel-v1.5.0-windows-x64.zip`) прямо в папку с `hoi4.exe` и запускайте игру как обычно. Подробнее — в `windows/README_WINDOWS.md`.

### Linux (Steam)
В Steam: **ПКМ по Hearts of Iron IV → Свойства → Параметры запуска**:
```bash
/путь/к/hoi4-accel/launch_hoi4.sh %command%
```
> **Важно:** не оставляйте флаг `-debug` в параметрах запуска при обычной игре — в режиме `-debug` сам движок HoI4 непрерывно пишет мегабайты файлов в `logs/metrics/`, заметно тормозя симуляцию.

---

## Что нового в `v1.5.0` (25 модулей движка и ИИ)

1. **`AiCaptureEmpty v2` (`ai_capture_empty = 1` — приоритетный захват узлов снабжения, портов и VP):**
   - Оценивает все безопасные смежные **пустые** вражеские провинции и выбирает самую ценную стратегическую цель: **узел снабжения (`+1000`) > порт (`+800`) > город с VP (`+100..+600`, поле `CProvince+0x38`) > фланг/котёл (`+50`) > обычная клетка (`+10`)**.
   - Динамический дневной лимит масштабируется от размера армии (`6` при `<40` див., `10` при `40..79` див., `14` при `>=80` див.), сохраняя полную защиту от котлов и MP-безопасность (`CMoveCommand` + `CanExecute(0)` + `CSession::Post`).
2. **`AiSmartAir` (`ai_smart_air = 1`, НОВОЕ в `v1.5.0` — концентрация авиации и современные самолёты, 12 `NDefines::NAI`):**
   - Перераспределение приоритетов авиации каждые **2 дня** вместо 4, усиленный фокус превосходства в воздухе (`AIR_SUPERIORITY_FACTOR 2.5→4.0`, `LAND_COMBAT_AIR_SUPERIORITY_IMPORTANCE 0.40→1.20`), обязательное прикрытие своих штурмовиков истребителями (`0.75→1.15`), меньше простаивающего перехвата (`0.25→0.15`), крупнее ударные группы CAS (`60→100` на бой, лимит `200→400`) и сниженные пороги Air XP для создания современных самолётов в BBA (`25→15`, резерв `50→25`, желание апгрейда `1.0→2.0`).
3. **`AiSmartEconomy` (`ai_smart_economy = 1`, НОВОЕ в `v1.5.0` — буферы логистики, ремонт, топливо и анти-спам союзников, 10 `NDefines::NAI`):**
   - Запас поездов (`1.20→1.45`) и грузовиков (`1.50→2.00`) для бесперебойной работы `ai_smart_supply`, ускоренный ремонт разбомблённых узлов/ЖД/фабрик (`0.30→0.55`), ранний вход в режим экономии топлива (`30д→45д`, выход `0.60→0.50`), остановка учений при активных боях (`10%→5%`), детерминированный выбор лучшего MIO (`3→1`), ускоренный апгрейд модульной техники (`4→8`), умеренное ограничение переразвёртывания дивизий (`MAX_SUPPLY_DIVISOR 1.75→2.00`) и защита от забивания чужих фронтов минорами (`FRONT_EVAL_PERCENT_TO_ASSIST_ALLY_FRONT 0.50→0.75`).
4. **Авто-резолвер `NDefines::NAI` по `.text` + единый живой лог `hoi4_accel.log`:**
   - При старте сканирует секцию `.text` по реальным границам ELF/PE, сам калибрует функции `fp64`/`i32`/`f32` и находит все **104 параметра** по имени и типу (защита от будущих патчей игры).
   - На Linux (как и на Windows) теперь автоматически пишется `hoi4_accel.log` рядом с `.so`: статус старта, первые 16 узлов и захватов с тегами `[HUB]/[PORT]/[VP]`, **живой пульс каждые 30 игровых дней** (`ms/day`, `FPS`, счётчики ИИ) и итоговая сводка сессии при выходе даже при `profile = 0`.

### Проверенные модули `v1.0` → `v1.4`
- **`AiSmartArmor` (`ai_smart_armor = 1`)** — промышленно-масштабируемый танковый/мех. ИИ (`CAIStrategyStore::GetStrategyValue`, `>= 22` воен. заводов с 1938+).
- **`AiSmartPeace` (`ai_smart_peace = 1`)** — анти-бордергор мирных конференций (`3x..5x` за смежность, `-95%` сухопутные анклавы).
- **`AiSmartAirbase` (`ai_smart_airbase = 1`)** — приоритет фронтовых `air_base` `3.2x` (`0.50 → 1.60`) + перебазирование при покрытии `< 75%`.
- **`QuietLog v2` / `FastAlloc` / `FastModifier` / `CountryGrain` / `CivilWarFix` / `AiThrottleMinors` / `FastSched` / `FastWait` / `FastYield` / `FastEvent` / `NoJobClock` / `Affinity` / `SmoothFPS` / `TargetFPS` / `FastSave` / `NoTelemetry`**.

---

## Конфигурация (`hoi4_accel.ini` и переменные окружения)

| Ключ в `hoi4_accel.ini` | Переменная окружения | По умолчанию | Описание |
| :--- | :--- | :---: | :--- |
| `preset` | `HOI4_ACCEL_PRESET` | `smooth` | `smooth` / `balanced` / `turbo` / `pure` (MP) / `none` |
| `ai_capture_empty` | `HOI4_ACCEL_AI_CAPTURE_EMPTY` | `1` | Нативный захват пустых вражеских клеток (`CMoveCommand`, защита от котлов) |
| `ai_smart_supply` | `HOI4_ACCEL_AI_SMART_SUPPLY` | `1` | Логистика v3: ЖД, моторизация + автопостройка `supply_node` (`>=12` зав., 2-hop BFS) |
| `ai_smart_naval` | `HOI4_ACCEL_AI_SMART_NAVAL` | `1` | Нормальные морские десанты на порты и концентрация Strike Force флота |
| `ai_tactical_prudence` | `HOI4_ACCEL_AI_TACTICAL_PRUDENCE` | `1` | Тактика v4: анти-перетасовка фронтов, сбережение снаряжения, кулаки `AIFC`, патч пустых клеток |
| `ai_smart_armor` | `HOI4_ACCEL_AI_SMART_ARMOR` | `1` | Умный танковый/мех. ИИ (`>=22` воен. заводов, 1938+, апгрейды и шаблоны танков) |
| `ai_smart_peace` | `HOI4_ACCEL_AI_SMART_PEACE` | `1` | Анти-бордергор на мирной конференции (бонус смежности `3x..5x`, штраф анклавам `-95%`) |
| `ai_smart_airbase` | `HOI4_ACCEL_AI_SMART_AIRBASE` | `1` | Умное расширение фронтовых авиабаз (`air_base` prio `3.2x`) и покрытие миссий |
| `ai_throttle_minors` | `HOI4_ACCEL_AI_THROTTLE_MINORS` | `1` | Разгрузка почасового ИИ спящих мирных миноров (`<12` обл.) |
| `fast_alloc` | `HOI4_ACCEL_FAST_ALLOC` | `1` | Lock-free slab + TLS аллокатор (`128 МБ`) для `<= 512 Б` |
| `fast_mod` | `HOI4_ACCEL_FAST_MOD` | `1` | Безветвевой `CMOV` бинарный поиск `CModifier::GetValue` |
| `country_grain` | `HOI4_ACCEL_COUNTRY_GRAIN` | `1` | `chunk=1` для параллельных циклов стран (`17..=220`) |
| `civil_war_fix` | `HOI4_ACCEL_CIVIL_WAR_FIX` | `1` | Устранение фриза при начале гражданских войн |
| `fast_sched` | `HOI4_ACCEL_FAST_SCHED` | `1` | Lock-free планировщик воркеров `PopTaskOrWait` |
| `fast_wait` | `HOI4_ACCEL_FAST_WAIT` | `1` | Lock-free `CTask::Wait` |
| `fast_yield` | `HOI4_ACCEL_FAST_YIELD` | `1` | Перехват циклов `sched_yield` / `SwitchToThread` |
| `fast_event` | `HOI4_ACCEL_FAST_EVENT` | `1` | Прямой `SYS_futex` пула потоков *(только Linux)* |
| `no_job_clock` | `HOI4_ACCEL_NO_JOB_CLOCK` | `1` | Вырезка системных часов на микрозадачах `ExecuteTask` |
| `affinity` | `HOI4_ACCEL_AFFINITY` | `1` | Привязка потоков к физическим ядрам и SMT |
| `quiet_log` | `HOI4_ACCEL_QUIET_LOG` | `1` | Дедупликатор спама `error.log` v2 (нечувствителен к номерам строк `RU_loc.txt`) |
| `fast_save` | `HOI4_ACCEL_FAST_SAVE` | `1` | Асинхронная запись сохранений без фриза диска |
| `no_telemetry` | `HOI4_ACCEL_NO_TELEMETRY` | `1` | Отключение телеметрии Paradox SDK |
| `target_fps` | `HOI4_ACCEL_TARGET_FPS` | от пресета | Целевой FPS при мульти-тике на 5-й скорости (`0` = выкл.) |
| `smooth_fps` | `HOI4_ACCEL_SMOOTH_FPS` | от пресета | Целевой FPS анти-фриза внутри тяжёлых тиков |
| `profile` | `HOI4_ACCEL_PROFILE` | `0` | Запись итогового отчёта по зонам и счётчикам при выходе |

---

## Откат между версиями (`v1.5.0` ↔ `v1.4.1` ↔ `v1.3.0` ↔ `v1.2.0` ↔ `v1.1.0` ↔ `v1.0.0`)

- **Через GitHub Releases (проще всего):** скачайте архив нужного релиза со вкладки **Releases** репозитория и замените `version.dll` (Windows) или `libhoi4_rust_accel.so` (Linux).
- **Точечно без смены версии:** любой модуль (`ai_capture_empty = 0`, `ai_smart_naval = 0`, `ai_smart_armor = 0`, `ai_smart_supply = 0` и т.д.) отключается одной строкой в `hoi4_accel.ini`.
- **Через Git:** `git checkout v1.3.0` (или любую раннюю метку) и пересоберите командами ниже.

## Пересборка обеих версий из исходников

```bash
# Linux (target/release/libhoi4_rust_accel.so)
RUSTFLAGS="-C target-cpu=native" cargo build --release

# Windows (windows/dist/version.dll + windows/dist/hoi4_accel.ini)
bash ./windows/build_win64.sh
```
