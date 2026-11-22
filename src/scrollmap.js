// The scroll positions of the editor and the preview, line for line.
//
// A point is a pair [editor, preview]: the scroll position of each pane
// when the same source line is at the top. Between two points, the panes
// move in proportion. The functions do not touch the page, so that a test
// can call them.

// Make the list of points for `mapPosition`. `points` are the measured
// pairs, in any order. `ends` is the pair of the largest scroll positions.
// The result goes from [0, 0] to `ends`, and each value only increases.
export function scrollPoints(points, ends) {
  const sorted = [...points].sort((a, b) => a[0] - b[0]);
  const result = [[0, 0]];
  for (const point of sorted) {
    const last = result[result.length - 1];
    const increases = point[0] > last[0] && point[1] >= last[1];
    if (increases && point[0] < ends[0] && point[1] < ends[1]) result.push(point);
  }
  result.push(ends);
  return result;
}

// Convert a scroll position of one pane to the position of the other pane.
// `from` and `to` are the index of each pane in a point: 0 is the editor,
// 1 is the preview.
export function mapPosition(points, position, from, to) {
  let index = 1;
  while (index < points.length - 1 && points[index][from] <= position) index += 1;
  const start = points[index - 1];
  const end = points[index];
  const length = end[from] - start[from];
  if (length <= 0) return start[to];
  const fraction = Math.min(1, Math.max(0, (position - start[from]) / length));
  return start[to] + fraction * (end[to] - start[to]);
}
