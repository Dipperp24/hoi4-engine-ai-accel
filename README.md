# hoi4-rust-accel (`v1.7.0` — Linux & Windows)

Нативный ускоритель движка Clausewitz и нечитерный усилитель ИИ для **Hearts of Iron IV** (`Operation Postern v1.20.x`, 64-бит) в двух синхронизированных сборках:
- **Linux (`LD_PRELOAD`, нативный Rust):** `libhoi4_rust_accel.so` + лаунчер `launch_hoi4.sh`
- **Windows (`version.dll` прокси, C++20 MSVC x64 ABI):** `windows/dist/version.dll` (подробная инструкция: `windows/README_WINDOWS.md`)
- **Единый конфиг и живой лог для обеих ОС:** `hoi4_accel.ini` и автоматический `hoi4_accel.log` (либо переменные окружения `HOI4_ACCEL_*`).

### Ключевые гарантии
- **100% неинвазивно:** оригинальные бинарники игры (`hoi4` и `hoi4.exe`) и игровые файлы на диске не изменяются ни на один байт.
- **Без читов и нарушения баланса:** ускоритель не трогает `NMilitary` / `NProduction` / `NCountry` (правила боя и производства одинаковы для игрока и бота) и не рисует боту бесплатные заводы, танки, опыт армии или снаряжение. Все улучшения ИИ работают строго через решения ИИ, нативные MP-безопасные команды (`CMoveCommand`, `CAddConstructionCommand`) и веса стратегий.
- **Устойчивость к патчам HoI4 (`v1.7.0`):** встроенный авто-резолвер `NDefines::NAI` сам сканирует секцию `.text` при старте, калибрует типы `fp64`/`i32`/`f32` и находит все **130 активных параметров ИИ** по имени и типу без привязки к фиксированным адресам `.data`/`.bss`.
- **Нулевые конфликты с модами:** работает прямо из `.so` / `version.dll` с ваниллой, всеми DLC, сохранениями и модами (*Road to 56, Kaiserreich/KaiserreduX, BlackICE, TNO, Millennium Dawn, The Fire Rises* и др.); `AiSmartTemplates` проверяет каждый батальон в `CSubUnitDatabase`, проверяет эпоху (`1930–1960`) и в не-ВМВ модах прозрачно отступает к шаблону мода.
- **Версионность и быстрый откат:** в GitHub Releases доступны все версии (`v1.0.0` … `v1.7.0`), а любой модуль можно мгновенно отключить флагом `= 0` в `hoi4_accel.ini`.

---

## Быстрый запуск

### Windows
Скопируйте `version.dll` и `hoi4_accel.ini` из `windows/dist/` (или из архива релиза `hoi4-accel-v1.7.0-windows-x64.zip`) прямо в папку с `hoi4.exe` и запускайте игру как обычно. Подробнее — в `windows/README_WINDOWS.md`.

### Linux (Steam)
В Steam: **ПКМ по Hearts of Iron IV → Свойства → Параметры запуска**:
```bash
/путь/к/hoi4-accel/launch_hoi4.sh %command%
```
> **Важно:** не оставляйте флаг `-debug` в параметрах запуска при обычной игре — в режиме `-debug` сам движок HoI4 непрерывно пишет мегабайты файлов в `logs/metrics/`, заметно тормозя симуляцию.

---

## Что нового в `v1.7.0` (28 модулей движка и ИИ)

1. **`AiSmartTemplates` (`ai_smart_templates = 1`, НОВОЕ в `v1.7.0` — годные шаблоны дивизий ИИ по году, техам и заводам):**
   - Нативный перехват единой точки выбора целевого шаблона **`CAITemplateDesigner::PickTargetEntry`** (`0x77f600` Linux / `0x1149c60` Windows), которой пользуются дизайнер шаблонов, планировщик производства, перевод дивизий на новый шаблон и приоритет траты XP.
   - Обходит баги ванильных скриптов Paradox (битая цепочка `replace_with = infantry_improved` в `generic.txt`, блокировка апгрейда средних танков через `armored_car1`, 15w пехота Италии в 1945 году, отсутствие `anti_air`/`logistics_company` у Германии, 4-танковые дивизии без мехпехоты в 1942–1945) и выдаёт **19 предсобранных мета-шаблонов `CAITemplateEntry`**, автоматически масштабируемых по **году**, **количеству заводов** и **реально открытым технологиям (`CSubUnit::IsUnlockedForCountry`)**:
     - **Пехота (`infantry`):** миноры `<12` зав. `9 inf` (`18w`) → 1936–38 `9 inf` (`18w`) → 1939+ `9 inf + 1 art` (`21w`) → 1941+ (`>=30` зав.) `9 inf + 2 art` (`24w`) → 1943+ мажоры (`>=70` зав. + ПТО) `9 inf + 2 art + 1 at` (`25w`), с полной поддержкой (`engineer`, `artillery`, `anti_air`, `anti_tank`, `logistics_company`).
     - **Танки (`armor`):** лёгкие `5 light + 5 mot` (`20w`) → средние 1939 `7 med + 8 mot` (`30w`) → средние 1941+ (`>=45` зав.) `9 med + 8 mot` (`34w`) → средние+мех 1941–45 `9 med + 9 mech` (`36w`) → современные 1945+ `9 modern + 9 mech` (`36w`), с логистикой/ПВО/ремротой/связью.
     - **Моторизованные / Механизированные / Спецназ / Гарнизон:** `10 mot` (`20w`) → `9 mot + 2 mot_art` (`24w`) → `12 mech` (`24w`) → `12 mech + 2 mot_art` (`30w`); горняки `9 mtn` (`18w`) → `8 mtn + 3 art` (`25w`); морпехи `9 mar` (`18w`) → `12 mar + 2 art` (`30w`); береговой гарнизон `6 inf + eng/art` (`12w`).
   - **Ускоренный пайплайн траты Army XP и перевода дивизий без читов:** бот по-прежнему платит полную цену XP, но чаще обновляет роли (`AI_UPDATE_ROLES_FREQUENCY_HOURS 48→24ч`) и проверяет шаблоны (`DAYS_BETWEEN_CHECK_BEST_TEMPLATE 5→2д`), выше приоритизирует шаблоны над духами армии (`DESIRE_USE_XP_TO_UPDATE_LAND_TEMPLATE 2.5→4.0`, `DESIRE_USE_XP_TO_UNLOCK_ARMY_SPIRIT 0.35→0.20`) и смелее переводит старые дивизии в поле (`UPGRADE_PERCENTAGE_OF_FORCES 0.35→0.50`, `UPGRADE_DIVISION_RELUCTANCE 4→2`).
   - **100% потокобезопасно и безопасно для модов:** все 19 шаблонов строятся 1 раз на главном потоке через нативный конструктор `CAITemplateEntry` после валидации в `CSubUnitDatabase`, далее строго read-only; игроки, нестандартные/не-ВМВ моды (`year < 1930` или `> 1960`) и роли с кастомными батальонами прозрачно получают исходный `orig_entry`.

### Проверенные модули `v1.0` → `v1.6`
- **`AiDivisionCap` (`ai_division_cap = 1`, `v1.6`)** — промышленный лимит дивизий ИИ (`CalcWantedUnits` + 7 `NDefines::NAI`: мажоры до 320/220, миноры до 120/70, без спама «калек» в 1942–1946).
- **`AiAntiWaterworld` (`ai_anti_waterworld = 1`, `v1.6`, 17 `NDefines::NAI`)** — защита от суицидальных морских перевозок, быстрые `AVOID`/`BLOCK` зон подлодок, топливо эскорту, чистка гарнизонов и экспедиций.
- **`FastSave v2` (`fast_save = 1`, `v1.6`)** — снятие блокирующего `fsync()`/`FlushFileBuffers()` + переключение zlib `deflateInit2_` в `Z_BEST_SPEED` (`level = 1`, в 2–4x быстрее сжатые автосейвы).
- **`AiCaptureEmpty v2` (`ai_capture_empty = 1`)** — приоритетный захват пустых узлов снабжения (`+1000`), портов (`+800`), городов с VP (`CProvince+0x38`) и флангов (`6/10/14` в день).
- **`AiSmartAir` (`ai_smart_air = 1`, 12 `NDefines::NAI`)** & **`AiSmartEconomy` (`ai_smart_economy = 1`, 10 `NDefines::NAI`)** — концентрация истребителей/CAS, апгрейд самолётов BBA, буфер поездов/грузовиков, ремонт, топливо, лучший MIO и защита от союзных миноров.
- **`AiSmartSupply v3` / `AiSmartNaval` / `AiTacticalPrudence v4` / `AiSmartArmor` / `AiSmartPeace` / `AiSmartAirbase`**.
- **`QuietLog v2` / `FastAlloc` / `FastModifier` / `CountryGrain` / `CivilWarFix` / `AiThrottleMinors` / `FastSched` / `FastWait` / `FastYield` / `FastEvent` / `NoJobClock` / `Affinity` / `SmoothFPS` / `TargetFPS` / `NoTelemetry`**.

---

## Конфигурация (`hoi4_accel.ini` и переменные окружения)

| Ключ в `hoi4_accel.ini` | Переменная окружения | По умолчанию | Описание |
| :--- | :--- | :---: | :--- |
| `preset` | `HOI4_ACCEL_PRESET` | `smooth` | `smooth` / `balanced` / `turbo` / `pure` (MP) / `none` |
| `ai_smart_templates` | `HOI4_ACCEL_AI_SMART_TEMPLATES` | `1` | Мета-шаблоны дивизий ИИ по году/техам/заводам (`PickTargetEntry`, 19 шаблонов) |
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

## Откат между версиями (`v1.7.0` ↔ `v1.6.0` ↔ `v1.5.0` ↔ `v1.4.1` ↔ `v1.3.0` ↔ `v1.2.0` ↔ `v1.1.0` ↔ `v1.0.0`)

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
