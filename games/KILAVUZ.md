# Tarif kılavuzu

Her oyun bir klasör ve içinde bir `recipe.toml` dosyasıdır. Yeni bir oyun için bir klasörü
kopyala (örneğin `ornek-tr`), `recipe.toml` dosyasını bir metin düzenleyiciyle değiştir, sonra
başlangıç sayfasındaki "Kendi oyunların" listesinden **Derle**'ye bas.

Ayar adları Türkçe, İngilizce ya da Ukraynaca yazılabilir. Türkçe harfli adlar tırnakla yazılır
(`"görev"`), harfsiz yazım tırnaksız da olur (`gorev`). Tam bir örnek: `ornek-tr/recipe.toml`.

## Bölümler

| Bölüm | Ne |
|---|---|
| `ad` | oyunun adı |
| `[harita]` | `osm` (harita dosyası) ya da `yer` (yer adı, internetten indirilir); `mevsim` (yaz, sonbahar, kış); `arazi` (yükseklik dosyası); `yikim`, `yikim_duzeyi` |
| `[oyuncu]` | oynanan karakter: `model` ya da `gorunus` (yazıyla: `gorunus = "kırmızı şapkalı dev bir şövalye"`; kımıltı onu oyunun karakterlerinden birinden ya da varlık tablosundan (dinozor, ejderha, fil, penguen, robot, kral… 95 varlık; `players/common/src/varliklar.txt`) yeni yapar; Türkçe, İngilizce ya da Ukraynaca: renkler, boy, en, şapka, taç, miğfer, saç, sakal, gözlük, maske, boynuz, pelerin, kanat, çanta, kılıç, kalkan, tabanca), `dur`, `yuru`, `kos` (hareket adları), `hareketler` (1, 2, 3... tuşları), `helikopter = true` |
| `[karakterler."tavşan"]` | yerine oynanabilecek başka karakterler, `[oyuncu]` gibi; `yurume_hizi`, `kosma_hizi` |
| `[[kalabalik]]` | yürüyenler: `model`, `sayi`, `aralik`; `kovalayanlar` (kaçı kovalar), `kovalayan_gorunusu` (zombi, polis, asker, hayalet, haydut); `hayvanlar`, `hayvan` (köpek, kedi) |
| `[vucutlar]` | kovalayanların ve hayvanların modelleri: `zombi = "../bodies/zombi.kimilti"` |
| `[gorev]` | `topla` (taş sayısı; 0: dayan), `sure` (saniye), `can`, `ulas = true` (uzak bir yere ulaş), `sirali = true` (yarış) |
| `[isik]` | `saat` (gündüz, gece), `golge`, `lambalar` |
| `[hava]` | `tur` (açık, yağmur, kar), `miktar` (0 ile 1 arası) |
| `[trafik]` | `araba` (sayı) |
| `[ses]` | `acik`, `ortam` (şehir, rüzgâr, yok), `muzik` |
| `[kamera]` | `gorunum` (uzak, yakın, kalabalık) |
| `[[esya]]` | hikâyenin eşyaları ve yerleri: `ad`, `tur` (eşya, yer), `uzaklik` (yakın, orta, uzak ya da metre), `gizli`, `model` |
| `[[kural]]` | `ne_zaman = "aldı anahtar"`, `yap = ["göster kapı", "söyle Kapı açıldı!"]` |
| `[gorunusler]` | eşya adlarına model: `"kapı" = "../things/kapi.sculta"` |

## Kurallar

Ne zaman: `aldı X`, `ulaştı X`, `hepsi`, `yakalandı`, `süre 60`, `devirdi 5`, `topladı 3`
(3 taş toplanınca).
Ne olur: `kazan`, `kaybet`, `can +1`, `süre +30`, `söyle yazı`, `göster X`, `gizle X`, `kovalayan +5`, `patlat X`,
`ışınla X` (oraya koyar), `gece`, `gündüz`, `hava yağmur 0.8` (`kar`, `açık`), `hız +50`.
`sonra 3` (3 saniye sonra) da bir "ne zaman"dır. Sayfada düz cümleyle de yazılır: "kuleye varınca
gece olsun", "iksiri içince hızlı koş", "3 saniye sonra kar yağsın".

Birisi konuşsun: `söyle Polis: Dur!` (başta: `süre 0`). Oyunda konuşanın adı üstte yazar; satırlar
sırayla gelir, dokununca sıradakine geçer. Alınacak ve varılacak her şey ekranda **Görevler**
listesinde, alınanlar **Çanta**da görünür (dokun ya da Tab).

Konuşulacak biri: `tur = "kişi"`, `der = ["Selam yolcu.", "Anahtar doğuda."]` (yanına yürüyünce
söyler; `ulaştı bekçi` kuralı da onunla konuşunca olur). Kilitli kapı: `gerekli = "anahtar"`
(anahtar çantada değilse kapıya varmak sayılmaz, oyuncuya ne eksik olduğu söylenir).

### Kendi kuralların (sınırsız)

- **Sayılar:** kuralların kendi sayıları olur; ekranda ⭐ ile görünür, hepsi 0'dan başlar.
  `puan +1`, `puan -2`, `puan = 0` değiştirir; `puan >= 10` (ya da `>`, `<`, `<=`, `=`) bekler.
  Ekrana yazmak için: `söyle Puan: {puan}`.
- **Birlikte:** `aldı anahtar ve puan >= 3` — ikisi de olunca.
- **Tekrar eden:** `her 30` her 30 saniyede bir; `her devirdi` her yaya devrildiğinde;
  `her topladı` her taş alındığında.
- **Bekleme:** `söyle Koş!; bekle 5; gizle kapı` — `bekle 5`ten sonrakiler 5 saniye sonra olur.
- **Soru:** `sor Bekçi: Yardım eder misin? / Evet / Hayır` — oyuncu ekranda birini seçer;
  seçtiği `cevap` sayısına yazılır (1, 2, …): `cevap = 1 => göster kapı`.

```toml
[[kural]]
ne_zaman = "her devirdi"
yap = ["puan +1", "söyle Puan: {puan}"]

[[kural]]
ne_zaman = "puan >= 10"
yap = ["kazan"]
```

Editörde "Kurallar" içindeki **Kod** kutusuna da aynı şekilde yazılır (`ne zaman => ne olsun`,
her satıra bir kural); "Kodu uygula" yanlışı hemen söyler.

## Modeller

Sculta-TR (`.sculta`), kımıltı (`.kimilti`, biçim ve hareket birlikte) ya da başka bir
programdan `.glb`. Örnekler: `things/` (eşyalar), `bodies/` (kovalayanlar, hayvanlar),
`karakterler/` (tavşan, köpek, kedi), `kahraman/` (insan karakter).

Hata olursa derleme ne olduğunu söyler; düzeltip yeniden **Derle**'ye bas.

### Drift

Betikte tek başına `drift` satırı oyuncuyu drift arabasına koyar; kayışların kazandırdığı puan `drift` sayısında durur:

```
drift
rule drift >= 3000 => kazan
```

Gaz + direksiyon kaydırır, Space el frenidir. Kayış sürdükçe çarpan ×5'e kadar çıkar; bir yere çarparsan o kayışın puanı yanar. "neon" kelimesi binalara parlayan tabelalar asar.
