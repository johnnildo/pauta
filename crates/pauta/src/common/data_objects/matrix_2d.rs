//! Port of `src/Common/DataObjects/Matrix2D.ts` (OSMD 1.9.7).

use super::point_f2d::PointF2D;

/// A 2x2 matrix, zero-initialised.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Matrix2D {
    matrix: [[f64; 2]; 2],
}

impl Matrix2D {
    pub fn new() -> Matrix2D {
        Matrix2D::default()
    }

    pub fn get_rotation_matrix(angle: f64) -> Matrix2D {
        let mut rotation = Matrix2D::new();
        let cos = angle.cos();
        let sin = angle.sin();
        rotation.matrix[0][0] = cos;
        rotation.matrix[0][1] = -sin;
        rotation.matrix[1][0] = sin;
        rotation.matrix[1][1] = cos;
        rotation
    }

    pub fn scalar_multiplication(&mut self, scalar: f64) {
        for row in self.matrix.iter_mut() {
            for value in row.iter_mut() {
                *value *= scalar;
            }
        }
    }

    pub fn get_transpose_matrix(&self) -> Matrix2D {
        let mut transpose = Matrix2D::new();
        for i in 0..2 {
            for j in 0..2 {
                transpose.matrix[i][j] = self.matrix[j][i];
            }
        }
        transpose
    }

    pub fn vector_multiplication(&self, point: &PointF2D) -> PointF2D {
        PointF2D::new(
            point.x * self.matrix[0][0] + point.y * self.matrix[0][1],
            point.x * self.matrix[1][0] + point.y * self.matrix[1][1],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_by_quarter_turn() {
        let angle = std::f64::consts::FRAC_PI_2;
        let rotated = Matrix2D::get_rotation_matrix(angle).vector_multiplication(&PointF2D::new(1.0, 0.0));
        assert_eq!(rotated, PointF2D::new(angle.cos(), angle.sin()));
        assert!(rotated.x.abs() < 1e-15 && rotated.y == 1.0);
    }

    #[test]
    fn transpose_inverts_rotation_and_scaling_scales() {
        let rotation = Matrix2D::get_rotation_matrix(0.3);
        let mut back = rotation.get_transpose_matrix();
        let p = back.vector_multiplication(&rotation.vector_multiplication(&PointF2D::new(2.0, 3.0)));
        assert!((p.x - 2.0).abs() < 1e-12 && (p.y - 3.0).abs() < 1e-12);
        back.scalar_multiplication(2.0);
        let q = back.vector_multiplication(&PointF2D::new(1.0, 0.0));
        assert_eq!(q, PointF2D::new(2.0 * 0.3f64.cos(), -(2.0 * 0.3f64.sin())));
    }
}
