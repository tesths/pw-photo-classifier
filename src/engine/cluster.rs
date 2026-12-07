//! 聚类（DBSCAN，余弦距离）与按人归档（合影自动进多个文件夹）。
use std::collections::HashMap;

/// 一条人脸记录
#[derive(Clone, Debug)]
pub struct FaceItem {
    pub image_idx: usize,     // 属于哪张图
    pub embedding: Vec<f32>,  // 512 维，已归一化
    pub score: f32,
}

/// 聚类结果
#[derive(Clone, Debug)]
pub struct ClusterResult {
    /// 每张图的脸所属聚类 id（-1 表示噪声）
    pub labels: Vec<i32>,
    /// 聚类数量
    pub n_clusters: usize,
}

/// DBSCAN 聚类，metric=cosine。距离 = 1 - dot（向量已归一化）
pub fn dbscan_cosine(items: &[FaceItem], eps: f32, min_samples: usize) -> ClusterResult {
    let n = items.len();
    let mut labels = vec![-2i32; n]; // -2 未访问, -1 噪声, >=0 簇
    let mut cluster_id = 0i32;

    // 预计算邻居（n 较小，O(n^2) 足够）
    let neighbors = |i: usize| -> Vec<usize> {
        let mut v = Vec::new();
        for j in 0..n {
            if i == j { continue; }
            let d = 1.0 - dot(&items[i].embedding, &items[j].embedding);
            if d <= eps { v.push(j); }
        }
        v
    };

    for i in 0..n {
        if labels[i] != -2 { continue; }
        let nb = neighbors(i);
        if nb.len() + 1 < min_samples {
            labels[i] = -1;
            continue;
        }
        // 新簇，种子扩展
        labels[i] = cluster_id;
        let mut seed: Vec<usize> = nb;
        let mut k = 0;
        while k < seed.len() {
            let j = seed[k];
            if labels[j] == -1 { labels[j] = cluster_id; }
            if labels[j] != -2 { k += 1; continue; }
            labels[j] = cluster_id;
            let nb2 = neighbors(j);
            if nb2.len() + 1 >= min_samples {
                for m in nb2 {
                    if labels[m] == -2 || labels[m] == -1 { seed.push(m); }
                }
            }
            k += 1;
        }
        cluster_id += 1;
    }

    ClusterResult { labels, n_clusters: cluster_id as usize }
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut s = 0.0;
    for i in 0..a.len().min(b.len()) { s += a[i] * b[i]; }
    s
}

/// 按聚类结果把照片分组：一张合影里出现几个簇，就进几个文件夹
pub struct Grouping {
    /// 簇 id -> 出现的图片索引集合（去重）
    pub groups: HashMap<i32, Vec<usize>>,
    /// 待确认（噪声脸所属的图片）
    pub noise_images: Vec<usize>,
}

pub fn group_by_cluster(items: &[FaceItem], result: &ClusterResult) -> Grouping {
    let mut groups: HashMap<i32, Vec<usize>> = HashMap::new();
    let mut noise_set = std::collections::BTreeSet::new();
    for (i, item) in items.iter().enumerate() {
        let lab = result.labels[i];
        if lab < 0 {
            noise_set.insert(item.image_idx);
        } else {
            let e = groups.entry(lab).or_default();
            if !e.contains(&item.image_idx) { e.push(item.image_idx); }
        }
    }
    Grouping { groups, noise_images: noise_set.into_iter().collect() }
}
