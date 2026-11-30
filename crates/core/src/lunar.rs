use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LunarDate {
    pub day: u32,
    pub month: u32,
    pub year: i32,
    pub leap: bool,
}

fn jd_from_date(dd: i32, mm: i32, yy: i32) -> i32 {
    let a = (14 - mm) / 12;
    let y = yy + 4800 - a;
    let m = mm + 12 * a - 3;
    let mut jd = dd + (153 * m + 2) / 5 + 365 * y + y / 4 - y / 100 + y / 400 - 32045;
    if jd < 2_299_161 {
        jd = dd + (153 * m + 2) / 5 + 365 * y + y / 4 - 32083;
    }
    jd
}

fn new_moon(k: i32) -> f64 {
    let k = k as f64;
    let t = k / 1236.85;
    let t2 = t * t;
    let t3 = t2 * t;
    let dr = PI / 180.0;
    let mut jd1 = 2_415_020.759_33 + 29.530_588_68 * k + 0.000_117_8 * t2 - 0.000_000_155 * t3;
    jd1 += 0.000_33 * ((166.56 + 132.87 * t - 0.009_173 * t2) * dr).sin();
    let m = 359.2242 + 29.105_356_08 * k - 0.000_033_3 * t2 - 0.000_003_47 * t3;
    let mpr = 306.0253 + 385.816_918_06 * k + 0.010_730_6 * t2 + 0.000_012_36 * t3;
    let f = 21.2964 + 390.670_506_46 * k - 0.001_652_8 * t2 - 0.000_002_39 * t3;
    let mut c1 = (0.1734 - 0.000_393 * t) * (m * dr).sin() + 0.0021 * (2.0 * dr * m).sin();
    c1 = c1 - 0.4068 * (mpr * dr).sin() + 0.0161 * (dr * 2.0 * mpr).sin();
    c1 -= 0.0004 * (dr * 3.0 * mpr).sin();
    c1 = c1 + 0.0104 * (dr * 2.0 * f).sin() - 0.0051 * (dr * (m + mpr)).sin();
    c1 = c1 - 0.0074 * (dr * (m - mpr)).sin() + 0.0004 * (dr * (2.0 * f + m)).sin();
    c1 = c1 - 0.0004 * (dr * (2.0 * f - m)).sin() - 0.0006 * (dr * (2.0 * f + mpr)).sin();
    c1 = c1 + 0.0010 * (dr * (2.0 * f - mpr)).sin() + 0.0005 * (dr * (2.0 * mpr + m)).sin();
    let deltat = if t < -11.0 {
        0.001 + 0.000_839 * t + 0.000_226_1 * t2 - 0.000_008_45 * t3 - 0.000_000_081 * t * t3
    } else {
        -0.000_278 + 0.000_265 * t + 0.000_262 * t2
    };
    jd1 + c1 - deltat
}

fn sun_longitude_rad(jdn: f64) -> f64 {
    let t = (jdn - 2_451_545.0) / 36525.0;
    let t2 = t * t;
    let dr = PI / 180.0;
    let m = 357.529_10 + 35_999.050_30 * t - 0.000_155_9 * t2 - 0.000_000_48 * t * t2;
    let l0 = 280.466_45 + 36_000.769_83 * t + 0.000_303_2 * t2;
    let mut dl = (1.914_600 - 0.004_817 * t - 0.000_014 * t2) * (dr * m).sin();
    dl += (0.019_993 - 0.000_101 * t) * (dr * 2.0 * m).sin() + 0.000_290 * (dr * 3.0 * m).sin();
    let mut l = (l0 + dl) * dr;
    l -= PI * 2.0 * (l / (PI * 2.0)).floor();
    l
}

fn sun_longitude_sector(day_number: i32, time_zone: f64) -> i32 {
    (sun_longitude_rad(day_number as f64 - 0.5 - time_zone / 24.0) / PI * 6.0).floor() as i32
}

fn new_moon_day(k: i32, time_zone: f64) -> i32 {
    (new_moon(k) + 0.5 + time_zone / 24.0).floor() as i32
}

fn lunar_month_11(yy: i32, time_zone: f64) -> i32 {
    let off = jd_from_date(31, 12, yy) - 2_415_021;
    let k = (off as f64 / 29.530_588_853).floor() as i32;
    let mut nm = new_moon_day(k, time_zone);
    let sun_long = sun_longitude_sector(nm, time_zone);
    if sun_long >= 9 {
        nm = new_moon_day(k - 1, time_zone);
    }
    nm
}

fn leap_month_offset(a11: i32, time_zone: f64) -> i32 {
    let k = ((a11 as f64 - 2_415_021.076_998_695) / 29.530_588_853 + 0.5).floor() as i32;
    let mut i = 1;
    let mut arc = sun_longitude_sector(new_moon_day(k + i, time_zone), time_zone);
    loop {
        let last = arc;
        i += 1;
        arc = sun_longitude_sector(new_moon_day(k + i, time_zone), time_zone);
        if arc == last || i >= 14 {
            break;
        }
    }
    i - 1
}

/// Convert Gregorian solar date to Vietnamese Lunar Calendar (UTC+7, Ho Ngoc Duc algorithm).
pub fn solar_to_lunar(year: i32, month: u32, day: u32) -> LunarDate {
    const TZ: f64 = 7.0;
    let day_number = jd_from_date(day as i32, month as i32, year);
    let k = ((day_number as f64 - 2_415_021.076_998_695) / 29.530_588_853).floor() as i32;
    let mut month_start = new_moon_day(k + 1, TZ);
    if month_start > day_number {
        month_start = new_moon_day(k, TZ);
    }
    let mut a11 = lunar_month_11(year, TZ);
    let mut b11 = a11;
    let mut lunar_year;
    if a11 >= month_start {
        lunar_year = year;
        a11 = lunar_month_11(year - 1, TZ);
    } else {
        lunar_year = year + 1;
        b11 = lunar_month_11(year + 1, TZ);
    }
    let lunar_day = (day_number - month_start + 1).max(1) as u32;
    let diff = ((month_start - a11) as f64 / 29.0).floor() as i32;
    let mut lunar_leap = false;
    let mut lunar_month = diff + 11;
    if b11 - a11 > 365 {
        let leap_off = leap_month_offset(a11, TZ);
        if diff >= leap_off {
            lunar_month = diff + 10;
            if diff == leap_off {
                lunar_leap = true;
            }
        }
    }
    if lunar_month > 12 {
        lunar_month -= 12;
    }
    if lunar_month >= 11 && diff < 4 {
        lunar_year -= 1;
    }
    LunarDate {
        day: lunar_day,
        month: lunar_month.clamp(1, 12) as u32,
        year: lunar_year,
        leap: lunar_leap,
    }
}

pub fn format_short(lunar: LunarDate, show_month: bool) -> String {
    if show_month || lunar.day == 1 {
        if lunar.leap {
            format!("{}/{}N", lunar.day, lunar.month)
        } else {
            format!("{}/{}", lunar.day, lunar.month)
        }
    } else {
        lunar.day.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vietnamese_lunar_known_dates() {
        // Matches Image 2: Mon 30 Nov 2026 = 22/10 lunar
        assert_eq!(solar_to_lunar(2026, 11, 30), LunarDate { day: 22, month: 10, year: 2026, leap: false });
        assert_eq!(solar_to_lunar(2026, 12, 1), LunarDate { day: 23, month: 10, year: 2026, leap: false });
        assert_eq!(solar_to_lunar(2026, 12, 6), LunarDate { day: 28, month: 10, year: 2026, leap: false });
        // Lunar New Years (Tet) in Vietnam (UTC+7)
        assert_eq!(solar_to_lunar(2025, 1, 29), LunarDate { day: 1, month: 1, year: 2025, leap: false });
        assert_eq!(solar_to_lunar(2026, 2, 17), LunarDate { day: 1, month: 1, year: 2026, leap: false });
        assert_eq!(solar_to_lunar(2027, 2, 6), LunarDate { day: 1, month: 1, year: 2027, leap: false });
    }

    #[test]
    fn short_formatting() {
        let d22 = LunarDate { day: 22, month: 10, year: 2026, leap: false };
        assert_eq!(format_short(d22, true), "22/10");
        assert_eq!(format_short(d22, false), "22");
        let d1 = LunarDate { day: 1, month: 11, year: 2026, leap: false };
        assert_eq!(format_short(d1, false), "1/11");
    }
}
