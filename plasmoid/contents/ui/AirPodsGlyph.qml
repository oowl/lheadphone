import QtQuick

Canvas {
    id: glyph

    property string shape: "pair"
    property color stroke: "#ffffff"

    onShapeChanged: requestPaint()
    onStrokeChanged: requestPaint()
    onWidthChanged: requestPaint()
    onHeightChanged: requestPaint()

    onPaint: {
        var ctx = getContext("2d")
        ctx.reset()
        var W = width
        var H = height
        ctx.strokeStyle = glyph.stroke
        ctx.lineWidth = Math.max(1.4, Math.min(W, H) * 0.09)
        ctx.lineCap = "round"
        ctx.lineJoin = "round"

        function leftBud() {
            ctx.beginPath()
            ctx.arc(W * 0.36, H * 0.26, W * 0.16, Math.PI * 0.2, Math.PI * 1.95)
            ctx.moveTo(W * 0.40, H * 0.42)
            ctx.lineTo(W * 0.40, H * 0.84)
            ctx.arcTo(W * 0.40, H * 0.94, W * 0.50, H * 0.94, W * 0.08)
            ctx.arcTo(W * 0.60, H * 0.94, W * 0.60, H * 0.84, W * 0.08)
            ctx.lineTo(W * 0.60, H * 0.44)
            ctx.stroke()
        }

        function rightBud() {
            ctx.save()
            ctx.translate(W, 0)
            ctx.scale(-1, 1)
            leftBud()
            ctx.restore()
        }

        function caseGlyph() {
            var x0 = W * 0.12
            var x1 = W * 0.88
            var y0 = H * 0.20
            var y1 = H * 0.86
            var r = W * 0.16
            ctx.beginPath()
            ctx.moveTo(x0 + r, y0)
            ctx.arcTo(x1, y0, x1, y0 + r, r)
            ctx.arcTo(x1, y1, x1 - r, y1, r)
            ctx.arcTo(x0, y1, x0, y1 - r, r)
            ctx.arcTo(x0, y0, x0 + r, y0, r)
            ctx.closePath()
            ctx.stroke()
            ctx.beginPath()
            ctx.moveTo(x0, H * 0.42)
            ctx.lineTo(x1, H * 0.42)
            ctx.stroke()
        }

        if (glyph.shape === "case") {
            caseGlyph()
        } else if (glyph.shape === "right") {
            rightBud()
        } else if (glyph.shape === "left") {
            leftBud()
        } else {
            ctx.save()
            ctx.translate(-W * 0.12, 0)
            leftBud()
            ctx.restore()
            ctx.save()
            ctx.translate(W * 0.12, 0)
            rightBud()
            ctx.restore()
        }
    }
}
