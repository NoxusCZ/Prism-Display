import AppKit

// Finder's icon coordinates use points measured from the top left.
let canvas = NSRect(x: 0, y: 0, width: 660, height: 360)
let image = NSImage(size: canvas.size)
image.lockFocus()
NSGradient(starting: NSColor(calibratedRed:0.99,green:0.99,blue:1,alpha:1),
           ending: NSColor(calibratedRed:0.89,green:0.91,blue:1,alpha:1))!.draw(in:canvas,angle: -90)
let purple = NSColor(calibratedRed:0.33,green:0.25,blue:0.78,alpha:1)
func center(_ title:String, _ y:CGFloat, _ size:CGFloat, _ weight:NSFont.Weight) {
    let style = NSMutableParagraphStyle()
    style.alignment = .center
    (title as NSString).draw(in:NSRect(x:0,y:y,width:660,height:size+10),withAttributes:[
        .font:NSFont.systemFont(ofSize:size,weight:weight),
        .foregroundColor:NSColor(calibratedRed:0.16,green:0.15,blue:0.33,alpha:1),
        .paragraphStyle:style])
}
center("Install PrismDisplay", 289, 25, .semibold)
center("Drag PrismDisplay into Applications", 24, 15, .medium)
let arrow = NSBezierPath()
arrow.lineWidth = 9
arrow.lineCapStyle = .round
arrow.lineJoinStyle = .round
arrow.move(to:NSPoint(x:274,y:193))
arrow.line(to:NSPoint(x:386,y:193))
arrow.move(to:NSPoint(x:356,y:223))
arrow.line(to:NSPoint(x:386,y:193))
arrow.line(to:NSPoint(x:356,y:163))
purple.setStroke()
arrow.stroke()
image.unlockFocus()
let bitmap = NSBitmapImageRep(data:image.tiffRepresentation!)!
try bitmap.representation(using:.png,properties:[:])!.write(to:URL(fileURLWithPath:CommandLine.arguments[1]))
