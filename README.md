# hoi4-rust-accel (`v1.6.0` — Linux & Windows)

Нативный ускоритель движка Clausewitz и нечитерный усилитель ИИ для **Hearts of Iron IV** (`Operation Postern v1.20.x`, 64-бит) в двух синхронизированных сборках:
- **Linux (`LD_PRELOAD`, нативный Rust):** `libhoi4_rust_accel.so` + лаунчер `launch_hoi4.sh`
- **Windows (`version.dll` прокси, C++20 MSVC x64 ABI):** `windows/dist/version.dll` (подробная инструкция: `windows/README_WINDOWS.md`)
- **Единый конфиг и живой лог для обеих ОС:** `hoi4_accel.ini` и автоматический `hoi4_accel.log` (либо переменные окружения `HOI4_ACCEL_*`).

### Ключевые гарантии
- **100% неинвазивно:** оригинальные бинарники игры (`hoi4` и `hoi4.exe`) и игровые файлы на диске не изменяются ни на один байт.
- **Без читов и нарушения баланса:** ускоритель не трогает `NMilitary` / `NProduction` / `NCountry` (правила боя и производства одинаковы для игрока и бота) и не рисует боту бесплатные заводы, танки или снаряжение. Все улучшения ИИ работают строго через решения ИИ, нативные MP-безопасные команды (`CMoveCommand`, `CAddConstructionCommand`) и веса стратегий.
- **Устойчивость к патчам HoI4 (`v1.6.0`):** встроенный авто-резолвер `NDefines::NAI` сам сканирует секцию `.text` при старте, калибрует типы `fp64`/`i32`/`f32` и находит все **128 активных параметров ИИ** по имени и типу без привязки к фиксированным адресам `.data`/`.bss`.
- **Нулевые конфликты с модами:** работает прямо из `.so` / `version.dll` с ваниллой, всеми DLC, сохранениями и модами (*Road to 56, Kaiserreich/KaiserreduX, BlackICE, TNO, Millennium Dawn, The Fire Rises* и др.).
- **Версионность и быстрый откат:** в GitHub Releases доступны все версии (`v1.0.0` … `v1.6.0`), а любой модуль можно мгновенно отключить флагом `= 0` в `hoi4_accel.ini`.

---

## Быстрый запуск

### Windows
Скопируйте `version.dll` и `hoi4_accel.ini` из `windows/dist/` (или из архива релиза `hoi4-accel-v1.6.0-windows-x64.zip`) прямо в папку с `hoi4.exe` и запускайте игру как обычно. Подробнее — в `windows/README_WINDOWS.md`.

### Linux (Steam)
В Steam: **ПКМ по Hearts of Iron IV → Свойства → Параметры запуска**:
```bash
/путь/к/hoi4-accel/launch_hoi4.sh %command%
```
> **Важно:** не оставляйте флаг `-debug` в параметрах запуска при обычной игре — в режиме `-debug` сам движок HoI4 непрерывно пишет мегабайты файлов в `logs/metrics/`, заметно тормозя симуляцию.

---

## Что нового в `v1.6.0` (27 модулей движка и ИИ)

1. **`AiDivisionCap` (`ai_division_cap = 1`, НОВОЕ в `v1.6.0` — промышленный лимит дивизий против лагов 1942–1946):**
   - Нативный перехват `CCountryAI::CalcWantedUnits` (`0x82d5e0` Linux / `0x0698f70` Windows): ограничивает целевое число дивизий ИИ (игроков не трогает!) строго по реальному количеству заводов, статусу мажора и состоянию войны:
     - **Мажоры:** в войне `2 * factories + 24` (до `320` див.), в мире `1.5 * factories + 16` (до `220` див.) — СССР/Германия/США не нерфятся.
     - **Миноры и марионетки:** в войне `1.5 * factories + 10` (до `120` див.), в мире `factories + 6` (до `70` див.) — 4-заводный Сальвадор/Южная Америка строят ~10–16 полноценных дивизий вместо 50–80 пустых «калек».
   - Плюс **7 активных `NDefines::NAI`** (`MIN_SUPPLY_USE_SANITY_CAP 100→20`, `WANTED_UNITS_MANPOWER_DIVISOR 21000→30000`, `WANTED_UNITS_WEIGHT_FACTORIES 0.45→0.55`, `WANTED_UNITS_WEIGHT_MANPOWER 0.30→0.20`, `WANTED_UNITS_MAX_WANTED_CAP 500→320`, чистка устаревших шаблонов `180→60д`, пересчёт лучшего шаблона `7→5д`).
2. **`AiAntiWaterworld` (`ai_anti_waterworld = 1`, НОВОЕ в `v1.6.0` — анти-Waterworld, защита конвоев и гарнизонов, 17 активных v1.20 `NDefines::NAI`):**
   - Увеличивает страх перевозки войск через вражеский флот (`TRANSFER_DANGER_HOSTILE_SHIPS 50→90`), включает авиаприкрытие морских перевозок (`NAVAL_TRANSFER_AIR_IMPORTANCE 0.0→1.5`), режет абсурдную дальность высадок (`200→140`) и завышает запас конвоев (`CONVOY_NEED_SAFETY_BUFFER 1.30→1.55`, `ESTIMATED_CONVOYS_PER_DIVISION 6→9`, `CONVOY_DEFICIT_BUILD_BOOST_MAX 150→220`).
   - Усиливает реакцию на подлодки: быстрее помечает опасные моря как `AVOID` (`250→150`) и `BLOCK` (`2500→1200`), поднимает угрозу за потопленный конвой (`25→45`), ускоряет приоритет защиты (`CONVOY_DANGER_FOR_MAX_IMPORTANCE 400→250`) и выделяет больше топлива эскорту (`0.15→0.25`).
   - Снимает раздутые гарнизоны и спам экспедициями (`AREA_DEFENSE_MINCAP_MAX_CAPITAL_DEFENSE 100→24`, `HOME_AREA 10→6`, `STATE_CONTROL_FOR_AREA_DEFENSE 0.40→0.65`, `MAX_UNITS_FACTOR_AREA_ORDER 0.75→0.55`, `NUM_DAYS_TO_PULL_EXPEDITIONARIES_BACK 14→30`, `MAX_REQUEST_EXPEDITIONARIES_ARMY_RATIO 0.30→0.20`).
3. **`FastSave v2` (обновлено внутри `fast_save = 1` — быстрые сжатые автосейвы в 2–4 раза быстрее):**
   - Кроме снятия блокирующих `fsync()`/`FlushFileBuffers()`, теперь перехватывает внутренний zlib `deflateInit2_` (`0x359a670` Linux / `0x24cd100` Windows) и переводит дефолтное/высокое сжатие (`level == -1` или `> 1`) в `Z_BEST_SPEED` (`level = 1`), не трогая `level == 0`. Формат `.hoi4` остаётся на 100% стандартным ZIP/zlib.

### Проверенные модули `v1.0` → `v1.5`
- **`AiCaptureEmpty v2` (`ai_capture_empty = 1`)** — приоритетный захват пустых узлов снабжения (`+1000`), портов (`+800`), городов с VP (`CProvince+0x38`) и флангов (`6/10/14` в день).
- **`AiSmartAir` (`ai_smart_air = 1`, 12 `NDefines::NAI`)** & **`AiSmartEconomy` (`ai_smart_economy = 1`, 10 `NDefines::NAI`)** — концентрация истребителей/CAS, апгрейд самолётов BBA, буфер поездов/грузовиков, ремонт, топливо, лучший MIO и защита от союзных миноров.
- **`AiSmartSupply v3` / `AiSmartNaval` / `AiTacticalPrudence v4` / `AiSmartArmor` / `AiSmartPeace` / `AiSmartAirbase`**.
- **`QuietLog v2` / `FastAlloc` / `FastModifier` / `CountryGrain` / `CivilWarFix` / `AiThrottleMinors` / `FastSched` / `FastWait` / `FastYield` / `FastEvent` / `NoJobClock` / `Affinity` / `SmoothFPS` / `TargetFPS` / `NoTelemetry`**.

---

## Конфигурация (`hoi4_accel.ini` и переменные окружения)

| Ключ в `hoi4_accel.ini` | Переменная окружения | По умолчанию | Описание |
| :--- | :--- | :---: | :--- |
| `preset` | `HOI4_ACCEL_PRESET` | `smooth` | `smooth` / `balanced` / `turbo` / `pure` (MP) / `none` |
| `ai_division_cap` | `HOI4_ACCEL_AI_DIVISION_CAP` | `1` | Промышленный лимит дивизий ИИ (`CalcWantedUnits` + 7 `NDefines::NAI`) |
| `ai_anti_waterworld` | `HOI4_ACCEL_AI_ANTI_WATERWORLD` | `1` | Анти-Waterworld, эскорт/AVOID/BLOCK конвоев, гарнизоны и экспедиции (17 `NDefines::NAI`) |
| `ai_capture_empty` | `HOI4_ACCEL_AI_CAPTURE_EMPTY` | `1` | Нативный захват пустых клеток v2 (`CMoveCommand`, приоритет Hub/Port/VP) |
| `ai_smart_supply` | `HOI4_ACCEL_AI_SMART_SUPPLY` | `1` | Логистика v3: ЖД, моторизация + автопостройка `supply_node` (`>=12` зав., 2-hop BFS) |
| `ai_smart_air` | `HOI4_ACCEL_AI_SMART_AIR` | `1` | Концентрация истребителей/CAS на боях, перераспределение 2д, апгрейд BBA |
| `ai_smart_economy` | `HOI4_ACCEL_AI_SMART_ECONOMY` | `1` | Буфер поездов/грузовиков, ремонт, топливо, лучший MIO, анти-спам союзников |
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
| `fast_save` | `HOI4_ACCEL_FAST_SAVE` | `1` | FastSave v2: без фриза `fsync`/`FlushFileBuffers` + zlib `Z_BEST_SPEED` (уровень 1) |
| `no_telemetry` | `HOI4_ACCEL_NO_TELEMETRY` | `1` | Отключение телеметрии Paradox SDK |
| `target_fps` | `HOI4_ACCEL_TARGET_FPS` | от пресета | Целевой FPS при мульти-тике на 5-й скорости (`0` = выкл.) |
| `smooth_fps` | `HOI4_ACCEL_SMOOTH_FPS` | от пресета | Целевой FPS анти-фриза внутри тяжёлых тиков |
| `profile` | `HOI4_ACCEL_PROFILE` | `0` | Запись итогового отчёта по зонам и счётчикам при выходе |

---

## Откат между версиями (`v1.6.0` ↔ `v1.5.0` ↔ `v1.4.1` ↔ `v1.3.0` ↔ `v1.2.0` ↔ `v1.1.0` ↔ `v1.0.0`)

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
