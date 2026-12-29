//! Matrix type: arithmetic, solve, determinant, rank, rref.

use super::error::CalcError;

// ============================ Matrix ============================

#[derive(Debug, Clone, PartialEq)]
pub struct Matrix {
    pub rows: usize,
    pub cols: usize,
    pub data: Vec<f64>, // row-major
}

impl Matrix {
    pub fn new(rows: usize, cols: usize) -> Self {
        Matrix { rows, cols, data: vec![0.0; rows * cols] }
    }

    pub fn from_rows(rows: Vec<Vec<f64>>) -> Result<Self, CalcError> {
        let n = rows.len();
        if n == 0 {
            return Err(CalcError::Shape("empty matrix".into()));
        }
        let m = rows[0].len();
        if m == 0 {
            return Err(CalcError::Shape("empty row".into()));
        }
        for r in &rows {
            if r.len() != m {
                return Err(CalcError::Shape("ragged matrix".into()));
            }
        }
        let mut data = Vec::with_capacity(n * m);
        for r in &rows {
            data.extend(r);
        }
        Ok(Matrix { rows: n, cols: m, data })
    }

    pub fn get(&self, i: usize, j: usize) -> f64 {
        self.data[i * self.cols + j]
    }

    pub fn scale(&self, s: f64) -> Matrix {
        Matrix {
            rows: self.rows,
            cols: self.cols,
            data: self.data.iter().map(|x| x * s).collect(),
        }
    }

    pub fn add(&self, o: &Matrix, s: f64) -> Result<Matrix, CalcError> {
        if self.rows != o.rows || self.cols != o.cols {
            return Err(CalcError::Shape(format!(
                "shapes {}x{} and {}x{} don't match",
                self.rows, self.cols, o.rows, o.cols
            )));
        }
        Ok(Matrix {
            rows: self.rows,
            cols: self.cols,
            data: self.data.iter().zip(&o.data).map(|(a, b)| a + s * b).collect(),
        })
    }

    pub fn mul(&self, o: &Matrix) -> Result<Matrix, CalcError> {
        if self.cols != o.rows {
            return Err(CalcError::Shape(format!(
                "can't multiply {}x{} by {}x{}",
                self.rows, self.cols, o.rows, o.cols
            )));
        }
        let mut out = Matrix::new(self.rows, o.cols);
        for i in 0..self.rows {
            for k in 0..self.cols {
                let a = self.get(i, k);
                if a == 0.0 {
                    continue;
                }
                for j in 0..o.cols {
                    out.data[i * o.cols + j] += a * o.get(k, j);
                }
            }
        }
        Ok(out)
    }

    pub fn transpose(&self) -> Matrix {
        let mut out = Matrix::new(self.cols, self.rows);
        for i in 0..self.rows {
            for j in 0..self.cols {
                out.data[j * self.rows + i] = self.get(i, j);
            }
        }
        out
    }

    pub fn det(&self) -> f64 {
        let n = self.rows;
        if n != self.cols {
            return 0.0;
        }
        let mut m = self.data.clone();
        let mut det = 1.0;
        for i in 0..n {
            let mut p = i;
            for k in i + 1..n {
                if m[k * n + i].abs() > m[p * n + i].abs() {
                    p = k;
                }
            }
            if m[p * n + i].abs() < 1e-300 {
                return 0.0;
            }
            if p != i {
                for j in 0..n {
                    m.swap(i * n + j, p * n + j);
                }
                det = -det;
            }
            det *= m[i * n + i];
            for k in i + 1..n {
                let f = m[k * n + i] / m[i * n + i];
                for j in i..n {
                    m[k * n + j] -= f * m[i * n + j];
                }
            }
        }
        det
    }

    /// Gauss-Jordan reduction of `[self | aug]` (aug: `self.rows x k` columns).
    fn rref_aug(&self, aug: &mut [f64]) -> usize {
        let n = self.rows;
        let c = self.cols;
        let k = aug.len() / n;
        let w = c + k;
        // Build [self | aug] as a contiguous n x w matrix.
        let mut m = Vec::with_capacity(n * w);
        for i in 0..n {
            for j in 0..c {
                m.push(self.data[i * c + j]);
            }
            for j in 0..k {
                m.push(aug[i * k + j]);
            }
        }
        let mut rank = 0usize;
        // Pivot only over the coefficient columns, never the augmented part.
        for col in 0..c {
            if rank == n {
                break;
            }
            let mut p = rank;
            for i in rank..n {
                if m[i * w + col].abs() > m[p * w + col].abs() {
                    p = i;
                }
            }
            if m[p * w + col].abs() < 1e-12 {
                continue;
            }
            if p != rank {
                for j in 0..w {
                    m.swap(rank * w + j, p * w + j);
                }
            }
            let d = m[rank * w + col];
            for j in 0..w {
                m[rank * w + j] /= d;
            }
            for i in 0..n {
                if i != rank {
                    let f = m[i * w + col];
                    if f != 0.0 {
                        for j in 0..w {
                            m[i * w + j] -= f * m[rank * w + j];
                        }
                    }
                }
            }
            rank += 1;
        }
        for i in 0..n {
            for j in 0..k {
                aug[i * k + j] = m[i * w + c + j];
            }
        }
        rank
    }

    pub fn inv(&self) -> Option<Matrix> {
        if self.rows != self.cols {
            return None;
        }
        let n = self.rows;
        let mut aug: Vec<f64> = (0..n * n).map(|i| if i / n == i % n { 1.0 } else { 0.0 }).collect();
        if self.rref_aug(&mut aug) != n {
            return None;
        }
        Some(Matrix { rows: n, cols: n, data: aug })
    }

    pub fn rank(&self) -> usize {
        let _n = self.rows;
        let mut aug = vec![0.0; 0];
        self.rref_aug(&mut aug)
    }

    /// Solve `self * x = b` where `b` is `n x 1`. Returns the solution column.
    pub fn solve(&self, b: &Matrix) -> Result<Matrix, CalcError> {
        if self.rows != self.cols {
            return Err(CalcError::Shape("A must be square".into()));
        }
        let n = self.rows;
        if b.rows != n {
            return Err(CalcError::Shape(format!("b must have {n} rows")));
        }
        let mut aug = b.data.clone();
        if self.rref_aug(&mut aug) != n {
            return Err(CalcError::Shape("matrix is singular".into()));
        }
        Ok(Matrix {
            rows: n,
            cols: b.cols,
            data: aug,
        })
    }

    /// Integer power, `n >= 0`.
    pub fn pow(&self, n: i64) -> Result<Matrix, CalcError> {
        if self.rows != self.cols {
            return Err(CalcError::Shape("matrix power needs a square matrix".into()));
        }
        let mut result = Matrix::new(self.rows, self.cols);
        for i in 0..self.rows {
            result.data[i * self.cols + i] = 1.0;
        }
        let mut base = self.clone();
        let mut e = n;
        while e > 0 {
            if e & 1 == 1 {
                result = result.mul(&base)?;
            }
            e >>= 1;
            if e > 0 {
                base = base.mul(&base)?;
            }
        }
        Ok(result)
    }
}
