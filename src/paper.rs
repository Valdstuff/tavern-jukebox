fn h(x: i32, y: i32, seed: i32) -> u32 {
    let mut v = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263)).wrapping_add(seed.wrapping_mul(1442695041)) as u32;
    v = (v ^ (v >> 13)).wrapping_mul(1274126177);
    v ^ (v >> 16)
}

fn n(x: f32, y: f32, seed: i32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (mut fx, mut fy) = (x - ix as f32, y - iy as f32);
    fx = fx * fx * (3.0 - 2.0 * fx);
    fy = fy * fy * (3.0 - 2.0 * fy);
    let g = |a: i32, b: i32| (h(a, b, seed) & 1023) as f32 / 1023.0;
    let (a, b, c, d) = (g(ix, iy), g(ix + 1, iy), g(ix, iy + 1), g(ix + 1, iy + 1));
    (a + (b - a) * fx) * (1.0 - fy) + (c + (d - c) * fx) * fy
}

fn l(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn pack(r: f32, g: f32, b: f32) -> u32 {
    0xFF000000 | ((r.clamp(0.0, 255.0) as u32) << 16) | ((g.clamp(0.0, 255.0) as u32) << 8) | b.clamp(0.0, 255.0) as u32
}

fn mix(c: &mut [f32; 3], to: [f32; 3], t: f32) {
    for i in 0..3 {
        c[i] = l(c[i], to[i], t);
    }
}

pub fn make(kind: u8, w: i32, hh: i32, seed: i32, k: f32, rad: f32) -> Vec<u32> {
    let mut px = vec![0u32; (w * hh) as usize];
    let (wf, hf) = (w as f32, hh as f32);
    for y in 0..hh {
        for x in 0..w {
            let (xf, yf) = (x as f32, y as f32);
            let (qx, qy) = ((xf + 0.5 - wf / 2.0).abs() - (wf / 2.0 - rad), (yf + 0.5 - hf / 2.0).abs() - (hf / 2.0 - rad));
            let d = (rad - (qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0))).max(0.0);
            let (sx, sy) = (if xf + 0.5 < wf / 2.0 { -1.0 } else { 1.0 }, if yf + 0.5 < hf / 2.0 { -1.0 } else { 1.0 });
            let (nx, ny) = if qx > 0.0 && qy > 0.0 {
                let m = qx.hypot(qy);
                (sx * qx / m, sy * qy / m)
            } else if qx > qy {
                (sx, 0.0)
            } else {
                (0.0, sy)
            };
            let grain = (h(x, y, seed + 3) & 255) as f32 / 255.0;
            let (u, v) = (xf / wf, yf / hf);
            let mut c;
            match kind {
                4 => {
                    let pw = 66.0 * k;
                    let idx = (xf / pw).floor();
                    let lx = xf - idx * pw;
                    let tint = (h(idx as i32, 7, seed) & 255) as f32 / 255.0;
                    let warp = (yf / (46.0 * k) + idx * 2.3).sin() * 5.0 * k + (n(xf / (60.0 * k), yf / (90.0 * k), seed + 8) - 0.5) * 14.0 * k;
                    let gx = xf + warp;
                    let fine = (gx / (2.4 * k) + n(xf / (9.0 * k), yf / (50.0 * k), seed + 1) * 7.0).sin() * 0.5 + 0.5;
                    let fine = fine * fine;
                    let flow = n(gx / (14.0 * k), yf / (150.0 * k), seed + 2);
                    let t = 0.5 * flow + 0.3 * fine + 0.2 * tint;
                    c = [l(52.0, 148.0, t), l(22.0, 70.0, t), l(8.0, 22.0, t)];
                    let kx = idx * pw + pw * (0.3 + 0.4 * ((h(idx as i32, 3, seed) & 255) as f32 / 255.0));
                    let ky = hf * (0.2 + 0.6 * ((h(idx as i32, 5, seed) & 255) as f32 / 255.0));
                    if h(idx as i32, 9, seed) % 3 == 0 {
                        let (ex, ey) = ((xf - kx) / (5.0 * k), (yf - ky) / (9.0 * k));
                        let r = (ex * ex + ey * ey).sqrt();
                        if r < 1.6 {
                            let ring = (r * 7.0).sin() * 0.5 + 0.5;
                            mix(&mut c, [30.0, 12.0, 4.0], (1.0 - r / 1.6) * (0.35 + 0.4 * ring));
                        }
                    }
                    let seam = 1.2 * k + n(xf / (30.0 * k), yf / (50.0 * k), seed + 4) * 1.4 * k;
                    if lx < seam || lx > pw - 0.5 * k {
                        mix(&mut c, [6.0, 3.0, 1.0], 0.9);
                    } else if lx < seam + 1.4 * k {
                        mix(&mut c, [6.0, 3.0, 1.0], 0.35);
                    }
                    if h(idx as i32, 11, seed) % 2 == 0 {
                        let cx = idx * pw + pw * (0.25 + 0.5 * ((h(idx as i32, 13, seed) & 255) as f32 / 255.0)) + (n(xf / (200.0 * k), yf / (30.0 * k), seed + 6) - 0.5) * 8.0 * k;
                        let reach = n(xf / (400.0 * k), yf / (70.0 * k), seed + 7);
                        if reach > 0.35 && (xf - cx).abs() < (0.6 + 0.9 * reach) * k {
                            mix(&mut c, [6.0, 3.0, 1.0], 0.8);
                        }
                    }
                    let (gx2, gy2) = (u - 0.15, v - 0.1);
                    let lit = (1.0 - (gx2 * gx2 + gy2 * gy2).sqrt() * 0.9).clamp(0.0, 1.0);
                    let f = 0.5 + 0.6 * lit;
                    c = [c[0] * f, c[1] * f, c[2] * f];
                }
                8 => {
                    let brush = n(xf / (160.0 * k), yf / (0.7 * k), seed);
                    let sheen = n(xf / (90.0 * k), yf / (40.0 * k), seed + 2);
                    c = [l(30.0, 52.0, v * 0.5 + brush * 0.5), l(34.0, 58.0, v * 0.5 + brush * 0.5), l(46.0, 74.0, v * 0.5 + brush * 0.5)];
                    mix(&mut c, [190.0, 200.0, 220.0], sheen * 0.07);
                    mix(&mut c, [0.0, 0.0, 0.0], grain * 0.05);
                    frame(&mut c, d, nx, ny, k, 3.4, [[150.0, 158.0, 178.0], [88.0, 94.0, 112.0], [36.0, 40.0, 52.0], [6.0, 8.0, 14.0]]);
                }
                _ => {
                    let (px_, py_) = (xf + 0.5 - wf / 2.0, yf + 0.5 - hf / 2.0);
                    c = [l(88.0, 50.0, v), l(53.0, 29.0, v), l(31.0, 16.0, v)];
                    let sheen = 1.0 - ((u * 0.7 + v * 0.5 - 0.42).abs() / 0.22).min(1.0);
                    mix(&mut c, [255.0, 214.0, 168.0], sheen * sheen * 0.11);
                    let fine = n(xf / (1.6 * k), yf / (1.6 * k), seed + 31) - 0.5;
                    let soft = n(xf / (60.0 * k), yf / (40.0 * k), seed + 32) - 0.5;
                    let t = fine * 0.07 + soft * 0.08;
                    c = [c[0] * (1.0 + t), c[1] * (1.0 + t), c[2] * (1.0 + t)];
                    if d < 1.3 * k {
                        mix(&mut c, [12.0, 6.0, 3.0], 0.7);
                    } else if d < 2.6 * k {
                        mix(&mut c, [255.0, 220.0, 180.0], 0.07 * (1.0 - (d - 1.3 * k) / (1.3 * k)));
                    }
                    let rr = rad - 6.2 * k;
                    let (a, b) = (wf / 2.0 - rad, hf / 2.0 - rad);
                    let (qx, qy) = (px_.abs() - a, py_.abs() - b);
                    let dd = ((qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0)) - rr).abs();
                    let hp = std::f32::consts::FRAC_PI_2;
                    let arc = rr * hp;
                    let (top, side) = (2.0 * a, 2.0 * b);
                    let sg = if py_ < -b && px_.abs() <= a {
                        px_ + a
                    } else if px_ > a && py_ < -b {
                        top + rr * (px_ - a).atan2(-(py_ + b)).clamp(0.0, hp)
                    } else if px_ > a && py_.abs() <= b {
                        top + arc + (py_ + b)
                    } else if px_ > a && py_ > b {
                        top + arc + side + rr * (py_ - b).atan2(px_ - a).clamp(0.0, hp)
                    } else if py_ > b && px_.abs() <= a {
                        top + 2.0 * arc + side + (a - px_)
                    } else if px_ < -a && py_ > b {
                        2.0 * top + 2.0 * arc + side + rr * (-(px_ + a)).atan2(py_ - b).clamp(0.0, hp)
                    } else if px_ < -a && py_.abs() <= b {
                        2.0 * top + 3.0 * arc + side + (b - py_)
                    } else {
                        2.0 * top + 3.0 * arc + 2.0 * side + rr * (-(py_ + b)).atan2(-(px_ + a)).clamp(0.0, hp)
                    };
                    let total = 2.0 * (top + side) + 4.0 * arc;
                    let cell = total / (total / (6.0 * k)).round().max(1.0);
                    let along = ((sg / cell).fract() - 0.5).abs() * cell;
                    let half = 1.9 * k;
                    let cap = (1.0 - (along - (half - 0.7 * k)) / (0.7 * k)).clamp(0.0, 1.0);
                    let across = (1.0 - (dd - 0.55 * k) / (0.5 * k)).clamp(0.0, 1.0);
                    let hole = (1.0 - dd / (1.9 * k)).clamp(0.0, 1.0);
                    if d > 2.0 * k {
                        mix(&mut c, [10.0, 5.0, 2.0], hole * 0.35 * (1.0 - cap * across));
                        let lit = 0.82 + 0.18 * (1.0 - dd / (0.8 * k)).clamp(0.0, 1.0);
                        mix(&mut c, [228.0 * lit, 200.0 * lit, 146.0 * lit], cap * across);
                    }
                }
            }
            px[(y * w + x) as usize] = pack(c[0], c[1], c[2]);
        }
    }
    px
}

fn frame(c: &mut [f32; 3], d: f32, nx: f32, ny: f32, k: f32, t: f32, p: [[f32; 3]; 4]) {
    let tk = t * k;
    if d < tk {
        let lit = nx * -0.6 + ny * -0.8;
        let lit = if d < tk * 0.5 { lit } else { -lit };
        let tt = lit * 0.5 + 0.5;
        *c = if tt > 0.5 {
            [l(p[1][0], p[0][0], (tt - 0.5) * 2.0), l(p[1][1], p[0][1], (tt - 0.5) * 2.0), l(p[1][2], p[0][2], (tt - 0.5) * 2.0)]
        } else {
            [l(p[2][0], p[1][0], tt * 2.0), l(p[2][1], p[1][1], tt * 2.0), l(p[2][2], p[1][2], tt * 2.0)]
        };
        if d < 0.8 * k || d > tk - 0.8 * k {
            mix(c, p[3], 0.85);
        }
    }
}
