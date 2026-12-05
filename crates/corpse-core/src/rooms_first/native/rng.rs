//! Replay-compatible subset of CPython 3.12's Random. The generator uses this
//! for layout rolls; NumPy's PCG64 lake stream is independent.
const N: usize = 624;
pub(super) struct Random {
    state: [u32; N],
    next: usize,
}
impl Random {
    pub(super) fn from_u64(seed: u64) -> Self {
        let words = [seed as u32, (seed >> 32) as u32];
        Self::from_words(&words[..if words[1] == 0 { 1 } else { 2 }])
    }

    pub(super) fn from_str(seed: &str) -> Self {
        // Random.seed(version=2) interprets UTF-8 || SHA-512(UTF-8)
        // as a big-endian integer. The MT initializer consumes 32-bit
        // words from least to most significant, omitting leading zeroes.
        let mut bytes = seed.as_bytes().to_vec();
        bytes.extend(sha512(seed.as_bytes()));
        let mut words: Vec<_> = bytes.rchunks(4).map(|word| {
            word.iter().fold(0u32, |out, &b| (out << 8) | u32::from(b))
        }).collect();
        while words.len() > 1 && words.last() == Some(&0) { words.pop(); }
        Self::from_words(&words)
    }

    fn from_words(words: &[u32]) -> Self {
        let mut state = [0; N];
        state[0] = 19_650_218u32;
        for i in 1..N {
            let p = state[i - 1];
            state[i] = 1_812_433_253u32.wrapping_mul(p ^ (p >> 30)).wrapping_add(i as u32);
        }
        let (mut i, mut j) = (1, 0);
        for _ in 0..N.max(words.len()) {
            let p = state[i - 1];
            state[i] = (state[i] ^ (p ^ (p >> 30)).wrapping_mul(1_664_525))
                .wrapping_add(words[j]).wrapping_add(j as u32);
            i += 1;
            if i == N { state[0] = state[N - 1]; i = 1; }
            j = (j + 1) % words.len();
        }
        for _ in 0..N - 1 {
            let p = state[i - 1];
            state[i] = (state[i] ^ (p ^ (p >> 30)).wrapping_mul(1_566_083_941)).wrapping_sub(i as u32);
            i += 1;
            if i == N { state[0] = state[N - 1]; i = 1; }
        }
        state[0] = 0x8000_0000;
        Self { state, next: N }
    }

    fn word(&mut self) -> u32 {
        if self.next == N {
            for i in 0..N {
                let x = (self.state[i] & 0x8000_0000) | (self.state[(i + 1) % N] & 0x7fff_ffff);
                self.state[i] = self.state[(i + 397) % N] ^ (x >> 1) ^
                    if x & 1 == 1 { 0x9908_b0df } else { 0 };
            }
            self.next = 0;
        }
        let mut y = self.state[self.next];
        self.next += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^ (y >> 18)
    }

    pub(super) fn random(&mut self) -> f64 {
        let a = u64::from(self.word() >> 5);
        let b = u64::from(self.word() >> 6);
        ((a << 26) + b) as f64 / ((1u64 << 53) as f64)
    }

    pub(super) fn bits(&mut self, bits: u32) -> u64 {
        match bits {
            0 => 0,
            1..=32 => (self.word() >> (32 - bits)).into(),
            33..=64 => u64::from(self.word()) | (u64::from(self.word() >> (64 - bits)) << 32),
            _ => panic!("native floor RNG accepts at most 64 bits per roll"),
        }
    }

    pub(super) fn below(&mut self, n: usize) -> usize {
        assert_ne!(n, 0);
        let k = usize::BITS - n.leading_zeros();
        loop {
            let x = self.bits(k) as usize;
            if x < n { return x; }
        }
    }

    pub(super) fn shuffle<T>(&mut self, xs: &mut [T]) {
        for i in (1..xs.len()).rev() {
            let j = self.below(i + 1);
            xs.swap(i, j);
        }
    }

    pub(super) fn sample_indices(&mut self, n: usize, k: usize) -> Vec<usize> {
        assert!(k <= n);
        // CPython switches to a shrinking pool when repeated draws from
        // a sparse set would cost more than allocating the population.
        let set_size = if k <= 5 { 21 } else {
            let mut power = 1usize;
            while power < 3 * k { power *= 4; }
            21 + power
        };
        if n <= set_size {
            let mut pool: Vec<_> = (0..n).collect();
            return (0..k).map(|i| {
                let j = self.below(n - i);
                let v = pool[j];
                pool[j] = pool[n - i - 1];
                v
            }).collect();
        }
        let mut seen = vec![false; n];
        (0..k).map(|_| loop {
            let j = self.below(n);
            if !seen[j] { seen[j] = true; break j; }
        }).collect()
    }

    pub(super) fn weighted(&mut self, weights: &[f64]) -> usize {
        let total: f64 = weights.iter().sum();
        assert!(total > 0. && total.is_finite());
        let roll = self.random() * total;
        let mut end = 0.;
        for (i, &w) in weights.iter().enumerate().take(weights.len() - 1) {
            end += w;
            if roll < end { return i; }
        }
        weights.len() - 1
    }
}

// FIPS 180-4 SHA-512 is used only for stable seed derivation, not for
// authentication. This avoids adding a dependency and a platform runtime.
fn sha512(bytes: &[u8]) -> [u8; 64] {
    const INITIAL: [u64; 8] = [
        0x6a09e667f3bcc908, 0xbb67ae8584caa73b, 0x3c6ef372fe94f82b, 0xa54ff53a5f1d36f1,
        0x510e527fade682d1, 0x9b05688c2b3e6c1f, 0x1f83d9abfb41bd6b, 0x5be0cd19137e2179,
    ];
    const ROUND: [u64; 80] = [
        0x428a2f98d728ae22, 0x7137449123ef65cd, 0xb5c0fbcfec4d3b2f, 0xe9b5dba58189dbbc,
        0x3956c25bf348b538, 0x59f111f1b605d019, 0x923f82a4af194f9b, 0xab1c5ed5da6d8118,
        0xd807aa98a3030242, 0x12835b0145706fbe, 0x243185be4ee4b28c, 0x550c7dc3d5ffb4e2,
        0x72be5d74f27b896f, 0x80deb1fe3b1696b1, 0x9bdc06a725c71235, 0xc19bf174cf692694,
        0xe49b69c19ef14ad2, 0xefbe4786384f25e3, 0x0fc19dc68b8cd5b5, 0x240ca1cc77ac9c65,
        0x2de92c6f592b0275, 0x4a7484aa6ea6e483, 0x5cb0a9dcbd41fbd4, 0x76f988da831153b5,
        0x983e5152ee66dfab, 0xa831c66d2db43210, 0xb00327c898fb213f, 0xbf597fc7beef0ee4,
        0xc6e00bf33da88fc2, 0xd5a79147930aa725, 0x06ca6351e003826f, 0x142929670a0e6e70,
        0x27b70a8546d22ffc, 0x2e1b21385c26c926, 0x4d2c6dfc5ac42aed, 0x53380d139d95b3df,
        0x650a73548baf63de, 0x766a0abb3c77b2a8, 0x81c2c92e47edaee6, 0x92722c851482353b,
        0xa2bfe8a14cf10364, 0xa81a664bbc423001, 0xc24b8b70d0f89791, 0xc76c51a30654be30,
        0xd192e819d6ef5218, 0xd69906245565a910, 0xf40e35855771202a, 0x106aa07032bbd1b8,
        0x19a4c116b8d2d0c8, 0x1e376c085141ab53, 0x2748774cdf8eeb99, 0x34b0bcb5e19b48a8,
        0x391c0cb3c5c95a63, 0x4ed8aa4ae3418acb, 0x5b9cca4f7763e373, 0x682e6ff3d6b2b8a3,
        0x748f82ee5defb2fc, 0x78a5636f43172f60, 0x84c87814a1f0ab72, 0x8cc702081a6439ec,
        0x90befffa23631e28, 0xa4506cebde82bde9, 0xbef9a3f7b2c67915, 0xc67178f2e372532b,
        0xca273eceea26619c, 0xd186b8c721c0c207, 0xeada7dd6cde0eb1e, 0xf57d4f7fee6ed178,
        0x06f067aa72176fba, 0x0a637dc5a2c898a6, 0x113f9804bef90dae, 0x1b710b35131c471b,
        0x28db77f523047d84, 0x32caab7b40c72493, 0x3c9ebe0a15c9bebc, 0x431d67c49c100d4c,
        0x4cc5d4becb3e42b6, 0x597f299cfc657e2a, 0x5fcb6fab3ad6faec, 0x6c44198c4a475817,
    ];
    let mut padded = bytes.to_vec();
    padded.push(0x80);
    while padded.len() % 128 != 112 { padded.push(0); }
    padded.extend(((bytes.len() as u128) * 8).to_be_bytes());
    let mut state = INITIAL;
    for block in padded.chunks_exact(128) {
        let mut w = [0u64; 80];
        for (dst, bytes) in w.iter_mut().zip(block.chunks_exact(8)) {
            *dst = u64::from_be_bytes(bytes.try_into().unwrap());
        }
        for i in 16..80 {
            let a = w[i - 15];
            let b = w[i - 2];
            let s0 = a.rotate_right(1) ^ a.rotate_right(8) ^ (a >> 7);
            let s1 = b.rotate_right(19) ^ b.rotate_right(61) ^ (b >> 6);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..80 {
            let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
            let choose = (e & f) ^ (!e & g);
            let t1 = h.wrapping_add(s1).wrapping_add(choose).wrapping_add(ROUND[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
            let majority = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(majority);
            [a,b,c,d,e,f,g,h] = [t1.wrapping_add(t2),a,b,c,d.wrapping_add(t1),e,f,g];
        }
        for (v, add) in state.iter_mut().zip([a,b,c,d,e,f,g,h]) { *v = v.wrapping_add(add); }
    }
    let mut out = [0; 64];
    for (bytes, w) in out.chunks_exact_mut(8).zip(state) { bytes.copy_from_slice(&w.to_be_bytes()); }
    out
}

#[test]
fn matches_cpython_seed_bit_draw_and_sample_vectors() {
    let expected = [
        (Random::from_u64(0), 3_626_764_237, 12, 16_422_101_724_900_707_500, 6, 0.04048437818077755,
            [16,15,12,25,9,28,11,18], [111,258,71,144,48,128]),
        (Random::from_u64(12_345_678_901_234), 107_551_873, 17, 15_225_021_769_106_859_244, 6, 0.529836717286035,
            [22,15,13,6,4,24,11,7], [186,177,254,139,32,80]),
        (Random::from_str(""), 4_124_137_760, 14, 3_816_387_820_137_540_352, 6, 0.86435024986849,
            [24,7,27,10,29,19,0,25], [167,187,24,235,199,157]),
        (Random::from_str("α:Apollyon:42"), 3_603_777_834, 24, 3_172_346_342_820_918_063, 5, 0.7003867231019412,
            [14,2,7,21,0,24,9,17], [133,71,85,240,94,104]),
        (Random::from_str(&"0123456789".repeat(20)), 1_834_012_907, 24, 11_145_425_857_590_745_283, 6, 0.09397606354420152,
            [25,19,7,28,18,22,9,0], [252,150,186,130,6,153]),
    ];
    for (mut r,a,b,c,d,e,f,g) in expected {
        assert_eq!(r.bits(32),a);
        assert_eq!(r.bits(5),b);
        assert_eq!(r.bits(64),c);
        assert_eq!(r.below(15),d);
        assert_eq!(r.random(),e);
        assert_eq!(r.sample_indices(30,8),f);
        assert_eq!(r.sample_indices(300,6),g);
    }
}

/// NumPy's default_rng(seed) for u64 entropy; lakes need this independent stream.
pub(super) struct Pcg64 {state:u128, increment:u128}
impl Pcg64{
    const MULT:u128=47_026_247_687_942_121_848_144_207_491_837_523_525;
    fn mix_state(entropy:u64)->[u64;4]{
        fn hashmix(mut v:u32,constant:&mut u32)->u32 {
            v^=*constant;
            *constant=constant.wrapping_mul(0x931e_8875);
            v=v.wrapping_mul(*constant);
            v^(v>>16)
        }
        fn mix(x:u32,y:u32)->u32{
            let d=0xca01_f9ddu32.wrapping_mul(x).wrapping_sub(0x4973_f715u32.wrapping_mul(y));
            d^(d>>16)
        }
        let mut c=0x43b0_d7e5;
        let mut pool=[entropy as u32,(entropy>>32) as u32,0,0].map(|x|hashmix(x,&mut c));
        for src in 0..pool.len(){
            for dst in 0..pool.len(){
                if src!=dst {pool[dst]=mix(pool[dst],hashmix(pool[src],&mut c));}
            }
        }
        let mut c=0x8b51_f9ddu32;
        let mut words=[0;8];
        for (i,w) in words.iter_mut().enumerate(){
            let v=pool[i%pool.len()]^c;
            c=c.wrapping_mul(0x58f3_8ded);
            let v=v.wrapping_mul(c);
            *w=v^(v>>16);
        }
        std::array::from_fn(|i|u64::from(words[2*i])|(u64::from(words[2*i+1])<<32))
    }
    pub(super) fn new(entropy:u64)->Self{
        let [a,b,c,d]=Self::mix_state(entropy);
        let seed=(u128::from(a)<<64)|u128::from(b);
        let increment=(((u128::from(c)<<64)|u128::from(d))<<1)|1;
        let mut rng=Self{state:0,increment};
        rng.advance();
        rng.state=rng.state.wrapping_add(seed);
        rng.advance();
        rng
    }
    fn advance(&mut self){self.state=self.state.wrapping_mul(Self::MULT).wrapping_add(self.increment);}
    fn word(&mut self)->u64{
        self.advance();
        (((self.state>>64)^self.state) as u64).rotate_right((self.state>>122) as u32)
    }
    pub(super) fn random(&mut self)->f64{(self.word()>>11) as f64 / ((1u64<<53) as f64)}
}

#[test]
fn matches_numpy_pcg64_stream() {
    for (seed,state,inc,next) in [
        (0,35399562948360463058890781895381311971,87136372517582989555478159403783844777,
            [11749869230777074271,4976686463289251617,755828109848996024,304881062738325533]),
        (62,128426267449967296868603617983286372649,92319835786430317700579384887367917887,
            [11239973176976419658,13793982764320217467,14401324847897039283,5309993589454486381]),
        (16422101724900707500,61167866305017770007600522563762243037,79983234383369610460769510058831251257,
            [6508892318460431846,5873534039013616139,12321976238925207894,9977150481248551500]),
        (u64::MAX,294777589713777894971777624378622791088,73721096341569855656437781216719622637,
            [12544278110101001871,15593249672699323225,136562751618339402,16501869284920798641]),
    ]{
        let mut r=Pcg64::new(seed);
        assert_eq!((r.state,r.increment),(state,inc));
        for n in next{assert_eq!(r.word(),n);}
    }
}
