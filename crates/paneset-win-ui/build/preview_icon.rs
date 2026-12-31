fn record(out: &mut Vec<u8>, resource: u16, id: u16, data: &[u8]) {
    let size = u32::try_from(data.len()).unwrap();
    let flags = if resource == 0 { 0 } else { 0x1030 };
    let header = [
        size,
        32,
        (u32::from(resource) << 16) | 0xffff,
        (u32::from(id) << 16) | 0xffff,
        0,
        flags,
        0,
        0,
    ];
    out.extend(header.into_iter().flat_map(u32::to_le_bytes));
    out.extend_from_slice(data);
    out.resize(out.len().next_multiple_of(4), 0);
}

pub fn resource(ico: &[u8]) -> Vec<u8> {
    assert_eq!(ico[..4], [0, 0, 1, 0]);
    let mut res = Vec::new();
    record(&mut res, 0, 0, &[]);
    let mut group = ico[..6].to_vec();
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    for id in 1..=count {
        let entry = &ico[6 + 16 * usize::from(id - 1)..];
        let length = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
        let offset = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
        record(&mut res, 3, id, &ico[offset..offset + length]);
        group.extend_from_slice(&entry[..12]);
        group.extend_from_slice(&id.to_le_bytes());
    }
    record(&mut res, 14, 1, &group);
    res
}
