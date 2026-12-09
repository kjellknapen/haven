use crate::camera::Frame;
use libwebrtc::video_frame::{BoxVideoFrame, VideoFormatType};

pub(in crate::camera) fn frame(frame: BoxVideoFrame) -> Result<Frame, String> {
    let width = frame.buffer.width();
    let height = frame.buffer.height();
    if width == 0 || height == 0 || width > 4096 || height > 2160 {
        return Err("Unsupported camera frame dimensions.".into());
    }
    let mut bgra = vec![0; width as usize * height as usize * 4];
    frame.buffer.to_argb(
        VideoFormatType::ARGB,
        &mut bgra,
        width * 4,
        width as i32,
        height as i32,
    );
    Ok(Frame {
        width,
        height,
        bgra,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use libwebrtc::video_frame::{I420Buffer, VideoBuffer, VideoFrame, VideoRotation};

    #[test]
    fn converts_decoded_red_video_into_opaque_bgra() {
        let mut yuv = I420Buffer::new(32, 32);
        let (y, u, v) = yuv.data_mut();
        y.fill(81);
        u.fill(90);
        v.fill(240);
        let decoded = VideoFrame::new(
            VideoRotation::VideoRotation0,
            Box::new(yuv) as Box<dyn VideoBuffer>,
        );
        let frame = frame(decoded).unwrap();
        assert_eq!((frame.width, frame.height), (32, 32));
        assert!(
            frame
                .bgra
                .chunks_exact(4)
                .all(|pixel| pixel[3] == 255 && pixel[0] < 8 && pixel[1] < 8 && pixel[2] > 230)
        );
    }
}
