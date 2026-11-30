# 原版 1.7.10 Bug 審計（對照 `Minecraft-1.7.10-Rust-Vulkan-Bug-Avoidance.md`）

依報告第 5 節的規則：每張票分類為 R / J / E / D / W；無法驗證的一律標 `UNKNOWN`，不猜 PASS；
尚未實作的系統標 `N/A`（等實作時必須回來補測試，不代表通過）。

**實作了某個系統時，回來把該系統的 N/A 票改成實際狀態。** 2026-11-20 整理時，系統已經存在但還沒重新審核的票
一律改標 `UNKNOWN（待審）`，說明欄寫出目前的實作狀況。

狀態欄：

- **PASS**：有自動化測試或可重現的檢查，且通過
- **FIXED**：移植時原樣重現了原版缺陷，已修正；`--vanilla-parity` 可切回原版行為
- **NOT FIXED**：已知會重現，尚未修
- **N/A**：對應的遊戲系統在本專案還不存在
- **UNKNOWN**：無法在此環境驗證

## 1. Release gates

| Gate | 狀態 | 依據 |
|---|---|---|
| G0 Build / startup | PASS（部分） | `cargo build --release` 乾淨通過；冷啟動多次無當機。Vulkan validation layer：**UNKNOWN**，本機未安裝 `VK_LAYER_KHRONOS_validation`（`--validate` 已支援，裝了 SDK 就會啟用並計數訊息）。讀取 Java 版存檔：PASS，含 `level.dat` 的資料夾以 Anvil 區域檔開啟與存回；`tools/AnvilHarness.java` 雙向比對方塊、中繼值、光照、高度圖全部一致 |
| G1 Deterministic replay | PASS（伺服端） | `sim::tests::replay_is_deterministic`：同種子＋同指令腳本跑三次，世界狀態雜湊一致，換種子則不同。腳本只有 120 tick，不是報告要求的 10 分鐘；玩家物理在客戶端依本機時鐘推進，未納入雜湊 |
| G2 Tick-order / redstone / rail | PASS（部分） | 鐵軌形狀推導（`BlockRailBase$Rail`）、絆線鉤、門與火把的鄰近更新已實作，結構比對中逐格與原版一致。紅石（導線、火把、中繼器、拉桿、按鈕、壓力板、紅石燈、活塞、TNT、音符盒、發射器、門）已實作並有測試（`sim::tests` 的紅石項目）。活塞照 `BlockPistonMoving` + `TileEntityPiston` 移植（兩 tick 的移動、推動實體）。礦車與偵測鐵軌已實作。比較器、漏斗：N/A |
| G3 Chunk streaming | PASS（部分） | 區塊卸載／重載後方塊一致（`sim::tests::save_and_reload_round_trips`）。生物只在已載入區塊內 tick，存檔另寫 `data/entities.txt`（Anvil 模式寫進區域檔的 `Entities`／`TileEntities`／`TileTicks`）。跨維度：PASS，地獄傳送門往返、終界傳送門與擊敗終界龍後返回皆有測試，各維度的世界分開保存 |
| G4 Vulkan render correctness | PASS（部分） | 2560×720 超寬畫面無透視；視窗縮放／最小化會重建 swapchain；座標 ±3,000,000 處渲染正常。都是人工看截圖，**沒有** golden screenshot 自動比對；device lost 未測；validation 見 G0 |
| G5 Save / crash consistency | PASS | `world::save::tests`：暫存檔＋fsync＋rename；寫到一半留下的暫存檔不影響舊檔；截斷、位元翻轉、長度欄位造假一律拒收且不 panic；未知欄位原樣保留。NBT：區域檔寫入用暫存檔＋rename，讀到損壞的區塊時當作不存在而重新生成，不 panic |
| G6 Network / fuzz | N/A | 無網路層 |
| G7 Audio | PASS（部分） | 同時發聲上限 64，超過則丟棄新聲音而不中斷舊的；混音後軟限幅（MC-1538）；找不到裝置或資源時靜音而不 panic（`audio::tests`）。預設裝置熱切換未處理 |
| G8 GUI / DPI / IME | PASS（部分） | HUD、物品欄、容器、選單依 GUI scale 縮放，人工截圖檢查。聊天與告示牌的文字輸入已實作；IME：UNKNOWN |
| G9 Soak | UNKNOWN | 沒有跑 2 小時測試 |
| G10 1.7.10 behavioral parity | PASS（世界生成）＋已知例外 | 見第 4 節 |

## 2. 已實作系統命中的票

| BUG-ID | CLASS | 原版行為 | 本專案結果 | 測試 / 依據 | STATUS | 檔案 |
|---|---|---|---|---|---|---|
| MC-10176 | R | 大橡樹、黑橡樹、叢林巨樹的樹枝原木無條件放置，可取代基岩等任何方塊 | 只放進樹木可生長的方塊 | 相容模式下與原版逐方塊一致；預設模式加了檢查 | FIXED | `world/features/bigtrees.rs`, `misc.rs` |
| 下雨時全村擠向同一扇門 | R | `Village.findNearestDoorUnrestricted` 在 16 格內只比門的限制計數；白天限制計數全為 0（只有夜間的 `EntityAIRestrictOpenDoor` 會加），嚴格小於使清單中第一扇門永遠勝出，下雨時全村村民以速度 1.0 衝向同一扇門 | 限制計數相同時取最近的門 | 玩家回報（2026-11-30）；`village::tests::unrestricted_door_is_the_nearest_one` | FIXED | `village.rs` |
| 不下雨的生態域村民白天亂跑 | R | `EntityAIMoveIndoors.shouldExecute` 的條件是「晚上或下雨或生態域不能打雷」，沙漠、熱帶草原、雪地永遠成立，村民整天以速度 1.0 衝向門內再出來，門一直開關 | 只在晚上、或這裡真的在下雨時進屋 | 玩家回報（2026-11-30）；`sim::tests::desert_villagers_stay_out_by_day`：沙漠門聲 30 次→0 | FIXED | `entity/mob/ai_village.rs` |
| 掉落物在樓梯上彈跳 | R | 樓梯的方塊邊界在 `addCollisionBoxesToList` 之後設回整格，`isBlockFullCube` 當成完整方塊；物品停在低階時 `pushOutOfBlocks` 一直把它往上推，落回再推，永遠彈跳 | 由多個碰撞箱組成、且實體沒碰到任何一個的方塊不推 | 玩家回報（2026-11-30）；`sim::tests::items_rest_on_the_low_step_of_stairs` | FIXED | `entity/base.rs` |
| MC-29490 | R | 1.7 光照黑斑：在高度圖下方新建的區段天空光全為 0 | 新區段的露天欄位直接給 15 | 這正是比對時在叢林樹冠下觀察到的現象 | FIXED | `world/server.rs` |
| MC-11571、MC-911 等光照黑斑 | R | 生成時樹木與裝飾寫進邊緣、17 格內有區塊未載入時 `updateLightByType` 直接放棄，留下露天的暗斑與黑色洞口；之後高度圖改變（樹冠燒掉、砍樹、爆炸）時 `updateSkylightNeighborHeight` 只修新舊高度之間，周圍差 1–3 級 | 區塊與八鄰居都載入、且不會再被裝飾寫入時，以 `computeLightValue` 的規則從頭重算整塊天空光與方塊光；高度圖改變的區塊 10 tick 後再重算一次（`world/relight.rs`） | 使用者 2026-11-19 截圖；種子 -2050906875735508110 在截圖位置生成後 881 格天空光與從頭計算不符，燒掉樹冠後 25 格；修正後都是 0（`burnt_canopy_light`） | FIXED | `world/relight.rs`, `world/server.rs`, `sim.rs` |
| （報告外）殭屍圍城 | R | `VillageSiege.findSpawnPos` 建立了座標卻不回傳，永遠是 null，所以 1.7.10 的殭屍圍城從不發生（亂數照樣消耗） | 回傳找到的座標，圍城照原版其餘規則發生 | `sim::tests::zombie_siege_at_midnight` | FIXED | `village.rs` |
| MC-7508 | R | `heightMap` 從最高區段頂層的下一格開始掃，漏看最頂那格 | 從頂層開始 | 程式碼對照 | FIXED | `world/server.rs` |
| MC-30630 | R | 雙層草／蕨上下半各自取群系色，顏色可能不同 | 上半使用下半的取樣高度 | 程式碼對照 | FIXED | `render/mesher.rs` |
| MC-31681 | R | 霧色隨玩家所在亮度變暗（樹下、室內） | 不再隨亮度變暗 | 程式碼對照 | FIXED | `game.rs` |
| MC-7908 | R | 出生點搜尋放棄後可能落在海中 | 再以螺旋搜尋最近的乾地 | 程式碼對照 | FIXED | `sim.rs` |
| MC-1168 | R | 睡蓮有時取代水方塊 | 放置由伺服端驗證：睡蓮必須在靜止水面上方，不取代水 | 程式碼對照 | FIXED | `sim.rs` |
| MC-46082 | R | 空欄位使裝飾器 `nextInt(0)` 丟例外當機 | 回傳 0，不當機 | 程式碼對照 | FIXED | `java/random.rs` |
| MC-4839 | R | 疾跑一段時間後自動停止（`sprintingTicksLeft`） | 沒有這個計時器 | `sprinting_speed_matches_vanilla` 跑 100 tick 仍在疾跑 | PASS | `entity/player.rs` |
| MC-455 | R | 站在整數座標上無法操作西北側方塊 | 碰撞與射線在整數座標正常 | `exact_integer_coordinates_collide_normally` | PASS（碰撞）；射線未單獨測 | `entity/player.rs`, `game.rs` |
| MC-3718 | R | 遠離原點時材質與效果錯位（浮點精度） | 頂點為區塊內座標，原點相對相機，世界座標 f64 | ±3,000,000 截圖正常 | PASS（人工） | `render/vk.rs` |
| MC-8684 | R | 寬螢幕可看穿方塊 | 視錐剔除用完整投影矩陣的六個平面 | 2560×720 截圖正常 | PASS（人工） | `render/vk.rs` |
| MC-61586 | R | 不透明度改變時客戶端凍結約 1 秒 | 光照在伺服器執行緒計算，渲染執行緒只收快照 | 架構 | PASS（架構） | `sim.rs` |
| MC-9553 | R | 半透明物件繪製順序錯誤 | 半透明以渲染區塊為單位由遠到近排序，區塊內照 `WorldRenderer` 的 y、z、x 順序、不寫深度（`glDepthMask(false)`），與原版相同；**區塊內不排序**，所以這張票的情況與原版一樣 | — | NOT FIXED（部分） | `render/vk.rs` |
| MC-3961 | R | 水、樹葉等方塊在上方被遮住後仍保留天空光 | 光照引擎是 1.7.10 的逐行移植，會重現 | — | NOT FIXED | `world/server.rs` |
| MC-954 | R | 水中出現懸空的空氣方塊 | 成因未確認 | — | UNKNOWN | — |
| MC-41414 | R | Mesa 色帶造成重複的粗糙邊線 | 與 1.7.10 相同。修正需改用後來版本的演算法，會改變地形 | — | NOT FIXED（保留原版地形） | `world/biome.rs` |
| MC-2324 | R | 玩家被流水困住 | 水流推力已照原版實作；此票的情境未重現測試 | `flowing_water_pushes_the_player_downstream` 只驗證推力存在 | UNKNOWN | `entity/player.rs` |

## 3. 43 張 Open / Reopened

| BUG-ID | CLASS | STATUS | 說明 |
|---|---|---|---|
| MC-201, MC-14, MC-868, MC-957, MC-3430, MC-9551, MC-40042, MC-42269 | R | UNKNOWN（待審） | 礦車（一般、箱子、動力、TNT）與鐵軌已實作，這些票還沒逐張重現 |
| MC-10653 | R | N/A | 比較器未實作 |
| MC-62492 | R | UNKNOWN（待審） | 活塞已照原版推動實體，墜落傷害累積的情境還沒測 |
| MC-67641 | R | UNKNOWN（待審） | 活塞與 `/setblock` 已實作，沒有 `/fill`；情境還沒測 |
| MC-12642 | R | NOT FIXED | 樓梯轉角形狀是 `BlockStairs` 的逐行移植（含此行為）；改用後來版本的規則會讓結構裡的樓梯外觀與原版不同 |
| MC-1531 | R | N/A | 物品展示框與畫未實作 |
| MC-1874, MC-19676 | R | UNKNOWN（待審） | 破壞粒子與裂痕已實作；冒險模式的限制還沒確認 |
| MC-3304 | R | PASS（構造上） | 攻擊只用手持物品的基礎傷害，不讀其他物品的附魔，所以不會把主手附魔套到別的物品上 |
| MC-12656 | R | UNKNOWN（待審） | 附魔台已實作（`ContainerEnchantment` 與原版逐筆一致），此票的情境還沒測 |
| MC-20463 | R | UNKNOWN | 掉落物物理已實作，梯子情境未重現測試 |
| MC-1538 | R | FIXED | 聲音上限 64 個且混音結果軟限幅，大量聲音同時播放不會爆音（`audio.rs`） |
| MC-61489, MC-64947, MC-2488, MC-30217, MC-3900, MC-46901, MC-56416, MC-64867 | R | UNKNOWN（待審） | GUI、聊天、文字輸入已實作，這些票還沒逐張重現 |
| MC-72028 | R | N/A | 生命與傷害已實作；閃電未實作 |
| MC-12918 | R | FIXED | 結構箱子在整個構件建好後重新決定朝向，不再朝向牆壁；`--vanilla-parity` 保留原版朝向（比對時一致） |
| MC-2110 | R | N/A | 傳送門與投射物（箭、火球）已實作，但只有玩家會穿越傳送門，投射物直接飛過，不會出現此票的畫面 |
| MC-34756, MC-36093, MC-4890, MC-39583, MC-45602 | R | N/A | 無網路／伺服器清單。存檔已採原子寫入，同一類風險（MC-39583）在世界存檔上有測試 |
| MC-779, MC-32110, MC-65065 | R | N/A | 生怪磚只記錄生物種類，尚不在方塊內顯示旋轉的生物，也沒有生怪礦車 |
| MC-13937, MC-38278, MC-14395 | R | UNKNOWN（待審） | 生物與可乘坐的礦車已實作；拴繩未實作 |
| MC-29512 | R | PASS（構造上） | 火已實作，雙層植物可燃。上半燒掉時下半在鄰近更新中直接移除，不產生掉落物；此行為沒有 `--vanilla-parity` 開關 |
| MC-8684 | R | PASS（人工） | 見第 2 節 |

## 4. G10：與原版的一致性

以反編譯的 1.7.10 類別實際執行並逐位元組比對（`tools/Harness.java`、`tools/PopHarness.java`）。

- **地形階段**（`provideChunk`）：8 個種子 × 1000 區塊，方塊、中繼值、群系全部一致。
- **裝飾階段**（`populate`，結構關閉）：3 個種子、每種群系各取一區、共 136 區，
  比對方塊、中繼值、天空光、方塊光。方塊與中繼值全部一致；光照 133 區一致。
- **結構**（`mapFeatures` 開啟）：10 個種子、50 多個村莊、廢棄礦坑、要塞、沙漠／叢林神殿與女巫小屋，
  逐格比對方塊、中繼值、天空光、方塊光。方塊、中繼值、方塊光全部一致；天空光只有種子 3 的一座沙漠神殿
  塔內一小塊封閉空間（約 100 格）不同，原因沒有查出來。
- **已知例外**：3 區（都在叢林）有天空光差異，位置在巨樹樹冠附近新建的空中區段，
  每區約五百格、原版為 15 而本專案為 0。原因沒有查出來。預設模式下這類格子由 MC-29490 的修正補上，
  只有 `--vanilla-parity` 會看到差異。

比對時保留的原版行為（不是 bug 票，但會影響結果）：

- 沼澤的「y=62 換成水＋睡蓮」實際上永不執行。
- `GenLayerHills` 的河流輸入層以 `worldGenSeed = 0` 運作。
- 群系槽位 161 與 160 是同一物件。
- 樹葉的 `isFullBlock()` 為 true，所以雲杉葉不覆蓋既有樹葉、蘑菇可長在樹葉上。
- 流動液體的擴散方向陣列是方塊物件的共用欄位，立即更新時會被遞迴覆寫。
- `WorldGenBigTree.heightLimit` 在每個群系物件上跨樹保留。

## 5. 與原版不同、但不是缺口的地方

專案不接受「刻意的簡化」（HANDOFF 第 2 節）。這裡只列原版本身就不固定、無法逐 tick 對上的部分，
以及可用 `--vanilla-parity` 還原的修正。其他任何與原版不同的地方都是缺口，寫進 [PARITY_TODO.md](PARITY_TODO.md)。

- 上表所有 FIXED 項目（可用 `--vanilla-parity` 還原）。
- 每隻生物有自己的亂數：原版是 `new Random()`，本來就不可重現，所以生物的移動路線不會與原版逐 tick 相同；
  世界生成時放置的動物位置用原版的裝飾亂數決定，與原版相同。
- 區塊載入順序固定為由近到遠的全序；原版取決於玩家移動與執行緒時序。
- 地獄邊緣少數岩漿穴與岩漿海的方塊光與 `PopHarness` 不同：原版的裝飾順序取決於區塊載入時機。
