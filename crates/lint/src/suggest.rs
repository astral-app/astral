const LETTERS_PER_MISTAKE: usize = 3;

fn normalized(name: &str) -> Vec<char> {
    name.chars()
        .filter(|character| *character != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

fn distance(left: &[char], right: &[char]) -> usize {
    let width = right.len() + 1;
    let mut rows = vec![0; (left.len() + 1) * width];

    for column in 0..width {
        rows[column] = column;
    }

    for row in 1..=left.len() {
        rows[row * width] = row;

        for column in 1..width {
            let changed = usize::from(left[row - 1] != right[column - 1]);
            let mut best = (rows[(row - 1) * width + column] + 1)
                .min(rows[row * width + column - 1] + 1)
                .min(rows[(row - 1) * width + column - 1] + changed);

            if row > 1
                && column > 1
                && left[row - 1] == right[column - 2]
                && left[row - 2] == right[column - 1]
            {
                best = best.min(rows[(row - 2) * width + column - 2] + 1);
            }

            rows[row * width + column] = best;
        }
    }

    rows[left.len() * width + right.len()]
}

pub fn closest<'a>(wanted: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let target = normalized(wanted);
    let limit = (target.len() / LETTERS_PER_MISTAKE).max(1);
    let mut best: Option<(usize, &str)> = None;
    let mut tied = false;

    for candidate in candidates {
        let letters = normalized(candidate);

        if candidate == wanted || letters.len().abs_diff(target.len()) > limit {
            continue;
        }

        let found = distance(&target, &letters);

        if found > limit || found >= target.len().max(1) {
            continue;
        }

        match best {
            Some((nearest, _)) if found > nearest => {}
            Some((nearest, name)) if found == nearest => tied |= name != candidate,
            _ => {
                best = Some((found, candidate));
                tied = false;
            }
        }
    }

    best.filter(|_| !tied).map(|(_, name)| name)
}

pub fn question(name: &str) -> String {
    format!("; did you mean '{name}'?")
}

pub fn hint<'a>(wanted: &str, candidates: impl IntoIterator<Item = &'a str>) -> String {
    closest(wanted, candidates).map_or_else(String::new, question)
}
