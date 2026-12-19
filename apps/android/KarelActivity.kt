package com.ederbravo.karel.preview

import android.app.Activity
import android.content.res.ColorStateList
import android.graphics.*
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.*
import android.widget.*
import uniffi.karel_ffi.*
import kotlin.math.floor
import kotlin.math.min
import kotlin.math.roundToInt

private val paper = Color.rgb(249, 249, 252)
private val ink = Color.rgb(33, 28, 57)
private val muted = Color.rgb(96, 93, 120)
private val line = Color.rgb(228, 227, 239)
private val brand = Color.rgb(96, 65, 219)
private val chipInk = Color.rgb(70, 45, 8)
private val red = Color.rgb(167, 25, 67)
private val goalTint = Color.rgb(240, 236, 255)
private val rules = listOf(
    "if_pick_one" to "Si hay fichas, recoge una",
    "while_pick_all" to "Mientras haya fichas, recoge una",
    "clear_all_except_last" to "Recoge todas excepto en la meta"
)

private enum class Icon { KAREL, BAG, MORE, DOWN, PLAY, PAUSE, PREV, NEXT, AGAIN }

class KarelActivity : Activity() {
    private val density get() = resources.displayMetrics.density
    private fun dp(v: Int) = (v * density).roundToInt()
    private val clock = Handler(Looper.getMainLooper())
    private var rule = 0
    private var refute = false
    private var large = true
    private var guess = 0
    private var step = 0
    private var playing = false
    private var started = false
    private lateinit var run: FaroReplay
    private lateinit var page: LinearLayout
    private lateinit var board: Board
    private lateinit var bag: TextView
    private lateinit var status: TextView
    private lateinit var previous: View
    private lateinit var next: View
    private val frame get() = run.frames[step]
    private val end get() = step == run.frames.lastIndex

    @Suppress("DEPRECATION")
    override fun onCreate(saved: Bundle?) {
        super.onCreate(saved)
        val screen = ScrollView(this).apply {
            isFillViewport = true
            isVerticalScrollBarEnabled = false
            setBackgroundColor(paper)
        }
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false)
            screen.setOnApplyWindowInsetsListener { view, insets ->
                val bars = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
                view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
                insets
            }
            if (Build.VERSION.SDK_INT < 35) {
                window.statusBarColor = Color.TRANSPARENT
                window.navigationBarColor = Color.TRANSPARENT
            }
        } else {
            window.statusBarColor = paper
            window.navigationBarColor = paper
            window.decorView.systemUiVisibility =
                View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR or View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR
        }
        page = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            val side = maxOf(20, (resources.configuration.screenWidthDp - 536) / 2)
            setPadding(dp(side), dp(12), dp(side), dp(24))
        }
        screen.addView(page)
        setContentView(screen)
        if (Build.VERSION.SDK_INT >= 30) {
            val light = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or
                WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
            window.insetsController?.setSystemBarsAppearance(light, light)
        }
        refute = saved?.getBoolean("refute") ?: false
        large = saved?.getBoolean("large", true) ?: true
        rule = saved?.getInt("rule") ?: 0
        load(saved?.getIntArray("map")?.map { it.toUInt() })
        if (saved != null) {
            guess = saved.getInt("guess")
            step = saved.getInt("step").coerceIn(0, run.frames.lastIndex)
            started = saved.getBoolean("started")
            render()
        }
    }

    override fun onSaveInstanceState(b: Bundle) {
        super.onSaveInstanceState(b)
        b.putBoolean("large", large)
        b.putBoolean("refute", refute)
        b.putInt("rule", rule)
        b.putIntArray("map", run.frames.first().cells.map { it.toInt() }.toIntArray())
        b.putInt("step", step)
        b.putInt("guess", guess)
        b.putBoolean("started", started)
    }

    override fun onPause() {
        pause()
        super.onPause()
    }

    private fun load(cells: List<UInt>? = null) {
        if (cells != null && cells.all { it == 0u }) {
            Toast.makeText(this, "Deja al menos una ficha en la ruta.", Toast.LENGTH_SHORT).show()
            return
        }
        clock.removeCallbacksAndMessages(null)
        playing = false
        run = routeReplay(rules[rule].first, cells, large)
        step = 0
        guess = 0
        started = false
        render()
    }

    private fun pause() {
        if (!playing) return
        clock.removeCallbacksAndMessages(null)
        playing = false
        render()
    }

    private fun tick() {
        if (!playing || end) return
        step++
        if (end) {
            pause()
        } else {
            // Keep the controls and board attached throughout playback.
            updateFrame()
            clock.postDelayed({ tick() }, if (large) 185L else 300L)
        }
    }

    private fun updateFrame() {
        bag.text = frame.bag.toString()
        bag.contentDescription = "Mochila, ${frame.bag} fichas"
        val goal = run.path.last()
        board.contentDescription = "Tablero de ${run.width} por ${run.height}. Karel en ${frame.position.x}, ${frame.position.y}. " +
            "Meta en ${goal.x}, ${goal.y}, con ${frame.cells.last()} zumbadores."
        board.invalidate()
        if (!started) return
        val defect = run.defect
        status.text = when {
            !end -> "${frame.action}    ·    $step / ${run.frames.lastIndex}"
            run.inconclusive -> "Prueba inconclusa"
            refute && defect == null -> "La regla pasó la prueba"
            refute && run.minimal -> "Contraejemplo mínimo"
            refute -> "Fallo en (${defect?.x}, ${defect?.y})"
            frame.bag.toInt() == guess -> "Acertaste · ${frame.bag} fichas"
            else -> "Predijiste $guess y recogió ${frame.bag}"
        }
        previous.available(step > 0)
        next.available(!end)
    }

    private fun choose(anchor: View, items: List<String>, select: (Int) -> Unit) {
        // Show the popup before pausing, without detaching its anchor.
        val resume = playing
        clock.removeCallbacksAndMessages(null)
        playing = false
        var changed = false
        PopupMenu(this, anchor).apply {
            items.forEachIndexed { i, name -> menu.add(0, i, i, name) }
            setOnMenuItemClickListener {
                changed = true
                select(it.itemId)
                true
            }
            setOnDismissListener {
                if (resume && !changed) render()
            }
            show()
        }
    }

    private fun options(anchor: View, modesOnly: Boolean) {
        val options = listOf("Predice", "Refuta", "Tablero 7 × 7", "Clásico 4 × 3", "Restablecer mapa")
        choose(anchor, if (modesOnly) options.take(2) else options) { i ->
            when (i) {
                0, 1 -> { refute = i == 1; load(run.frames.first().cells) }
                2, 3 -> { large = i == 2; load() }
                else -> load()
            }
        }
    }

    private fun row() = LinearLayout(this).apply { gravity = Gravity.CENTER_VERTICAL }
    private fun LinearLayout.gap() = addView(Space(context), LinearLayout.LayoutParams(0, 1, 1f))
    private fun LinearLayout.icon(type: Icon, color: Int, size: Int, width: Int = size) =
        addView(Symbol(type, color, size), dp(width), dp(size))

    private fun block(view: View, height: Int, margin: Int = 0) {
        page.addView(view, LinearLayout.LayoutParams(-1, if (height < 0) height else dp(height)).apply {
            topMargin = dp(margin)
        })
    }

    private fun space(weight: Float) = page.addView(Space(this), LinearLayout.LayoutParams(1, 0, weight))

    private fun label(value: String, size: Int, color: Int = ink, bold: Boolean = false) =
        TextView(this).apply {
            text = value
            textSize = size.toFloat()
            setTextColor(color)
            typeface = if (bold) Typeface.DEFAULT_BOLD else Typeface.DEFAULT
            gravity = Gravity.CENTER_VERTICAL
            includeFontPadding = false
        }

    private fun fill(color: Int, radius: Int) = GradientDrawable().apply {
        setColor(color)
        cornerRadius = dp(radius).toFloat()
    }

    private fun View.action(name: String, color: Int = Color.TRANSPARENT, click: (View) -> Unit) {
        contentDescription = name
        isFocusable = true
        val ripple = if (color == brand) 0x44FFFFFF else 0x166041DB
        background = RippleDrawable(ColorStateList.valueOf(ripple), fill(color, 15), fill(Color.WHITE, 15))
        setOnClickListener { click(it) }
    }

    private fun View.available(enabled: Boolean) {
        isEnabled = enabled
        alpha = if (enabled) 1f else 0.3f
    }

    private fun render() {
        page.removeAllViews()
        block(row().apply {
            icon(Icon.KAREL, brand, 34)
            addView(label("Ruta del faro", 23, ink, true).apply { setPadding(dp(10), 0, 0, 0) })
            gap()
            addView(Symbol(Icon.MORE, ink, 25).apply {
                action("Opciones del mapa") { options(it, false) }
            }, dp(48), dp(48))
        }, 52)
        space(0.34f)
        block(row().apply {
            addView(row().apply {
                addView(label(if (refute) "Refuta" else "Predice", 16, brand, true))
                icon(Icon.DOWN, brand, 15, 28)
                action("Cambiar modo") { options(it, true) }
            }, -2, dp(48))
            gap()
            icon(Icon.BAG, muted, 25)
            bag = label("", 17, ink, true).apply { gravity = Gravity.CENTER }
            addView(bag, dp(32), -2)
        }, 48, 8)
        board = Board()
        block(board, -2, 10)
        space(0.46f)
        block(row().apply {
            gravity = Gravity.CENTER
            addView(label(rules[rule].second, 16, muted, true).apply {
                gravity = Gravity.CENTER
                maxWidth = dp(min(460, resources.configuration.screenWidthDp - 80))
            })
            icon(Icon.DOWN, muted, 16, 28)
            action("Regla. ${rules[rule].second}") { anchor ->
                choose(anchor, rules.map { it.second }) { i -> rule = i; load(run.frames.first().cells) }
            }
        }, 54, 10)
        space(0.20f)
        if (started) playback() else challenge()
        updateFrame()
    }

    private fun challenge() {
        if (refute) {
            block(label("Toca la ruta para cambiar las fichas.", 16, muted).apply {
                gravity = Gravity.CENTER
            }, 52, 16)
        } else {
            block(row().apply {
                addView(label("¿Cuántas recogerá?", 17, ink, true), LinearLayout.LayoutParams(0, -2, 1f))
                addView(row().apply {
                    background = fill(Color.rgb(238, 235, 252), 15)
                    val number = label("$guess", 20, ink, true).apply { gravity = Gravity.CENTER }
                    val minus = label("−", 23, brand).apply { gravity = Gravity.CENTER }
                    val plus = label("+", 23, brand).apply { gravity = Gravity.CENTER }
                    val maxGuess = frame.cells.sum().toInt()
                    fun update(delta: Int) {
                        guess = (guess + delta).coerceIn(0, maxGuess)
                        number.text = "$guess"
                        minus.available(guess > 0)
                        plus.available(guess < maxGuess)
                    }
                    minus.action("Restar") { update(-1) }
                    plus.action("Sumar") { update(1) }
                    update(0)
                    addView(minus, dp(48), dp(48))
                    addView(number, dp(30), -2)
                    addView(plus, dp(48), dp(48))
                })
            }, 52, 16)
        }
        val title = if (refute) "Probar mapa" else "Comprobar"
        block(row().apply {
            gravity = Gravity.CENTER
            icon(Icon.PLAY, Color.WHITE, 18, 32)
            addView(label(title, 17, Color.WHITE, true))
            action(title, brand) {
                started = true
                playing = true
                render()
                tick()
            }
        }, 56, 18)
    }

    private fun playback() {
        status = label("", 17, ink, true).apply { gravity = Gravity.CENTER }
        block(status, 52, 16)
        block(row().apply {
            gap()
            previous = Symbol(Icon.PREV, brand, 24).apply {
                action("Retroceder") { pause(); step = (step - 1).coerceAtLeast(0); render() }
            }
            addView(previous, dp(54), dp(54))
            gap()
            val symbol = when { end -> Icon.AGAIN; playing -> Icon.PAUSE; else -> Icon.PLAY }
            val name = when { end -> "Volver a probar"; playing -> "Pausar"; else -> "Continuar" }
            addView(Symbol(symbol, Color.WHITE, 23).apply {
                action(name, brand) {
                    when {
                        end -> load(run.frames.first().cells)
                        playing -> pause()
                        else -> { playing = true; render(); tick() }
                    }
                }
            }, dp(86), dp(56))
            gap()
            next = Symbol(Icon.NEXT, brand, 24).apply {
                action("Avanzar") { pause(); step = (step + 1).coerceAtMost(run.frames.lastIndex); render() }
            }
            addView(next, dp(54), dp(54))
            gap()
        }, 56, 18)
    }

    // Decode each shared SVG export once per activity.
    private val glyphs by lazy {
        listOf("mark", "goal", "bag", "beeper", "error", "play").associateWith { name ->
            assets.open("karel-$name.png").use { requireNotNull(BitmapFactory.decodeStream(it)) }
        }
    }
    private val glyphPaint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val glyphBounds = RectF()

    private fun Canvas.glyph(name: String, size: Float, x: Float = 0f, y: Float = 0f) {
        val r = size / 2
        glyphBounds.set(x-r, y-r, x+r, y+r)
        drawBitmap(glyphs.getValue(name), null, glyphBounds, glyphPaint)
    }

    private inner class Symbol(private val icon: Icon, color: Int, size: Int) : View(this@KarelActivity) {
        private val scale = dp(size) / 24f
        private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            this.color = color
            strokeWidth = 2.1f
            strokeCap = Paint.Cap.ROUND
            strokeJoin = Paint.Join.ROUND
        }

        override fun onDraw(c: Canvas) {
            c.translate(width * 0.5f, height * 0.5f)
            c.scale(scale, scale)
            val p = paint
            p.style = Paint.Style.FILL
            when (icon) {
                Icon.KAREL -> c.glyph("mark", 24f)
                Icon.MORE -> for (i in -1..1) c.drawCircle(i * 7f, 0f, 1.8f, p)
                Icon.PLAY -> c.glyph("play", 24f)
                Icon.PAUSE -> for (x in listOf(-7f, 3f)) c.drawRoundRect(x, -8f, x + 4f, 8f, 1f, 1f, p)
                Icon.BAG -> c.glyph("bag", 24f)
                Icon.AGAIN -> {
                    p.style = Paint.Style.STROKE
                    c.drawArc(-8f, -8f, 8f, 8f, -135f, 300f, false, p)
                    c.drawPath(Path().apply {
                        moveTo(-6f, -10f); lineTo(-6f, -5f); lineTo(-1f, -5f)
                    }, p)
                }
                else -> {
                    if (icon == Icon.PREV) c.rotate(90f)
                    if (icon == Icon.NEXT) c.rotate(-90f)
                    p.style = Paint.Style.STROKE
                    c.drawPath(Path().apply {
                        moveTo(-6f, -3f); lineTo(0f, 3f); lineTo(6f, -3f)
                    }, p)
                }
            }
        }
    }

    private inner class Board : View(this@KarelActivity) {
        private val p = Paint(Paint.ANTI_ALIAS_FLAG)
        private val columns = run.width.toInt()
        private val rows = run.height.toInt()
        private val cell get() = (width - dp(28)) / columns.toFloat()
        private val leftEdge = dp(22).toFloat()
        private val topEdge = dp(2).toFloat()
        private val dashed = DashPathEffect(floatArrayOf(2.8f * density, 5f * density), 0f)
        private val bold = Typeface.create("sans-serif-rounded", Typeface.BOLD)
        private val editable = refute && !started
        private val trail = Path()
        private fun x(a: FfiCoord) = (a.x.toInt() - 0.5f) * cell
        private fun y(a: FfiCoord) = (rows + 0.5f - a.y.toInt()) * cell

        override fun onMeasure(w: Int, h: Int) {
            val width = MeasureSpec.getSize(w)
            val height = (width - dp(28)) * rows.toFloat() / columns + dp(28)
            setMeasuredDimension(width, height.roundToInt())
        }

        override fun onSizeChanged(w: Int, h: Int, oldW: Int, oldH: Int) {
            trail.rewind()
            run.path.forEachIndexed { i, a ->
                if (i == 0) trail.moveTo(x(a), y(a)) else trail.lineTo(x(a), y(a))
            }
        }

        override fun onTouchEvent(e: MotionEvent): Boolean {
            if (!editable) return false
            if (e.action == MotionEvent.ACTION_UP) {
                val col = floor((e.x - leftEdge) / cell).toInt() + 1
                val row = rows - floor((e.y - topEdge) / cell).toInt()
                val i = run.path.indexOfFirst { it.x.toInt() == col && it.y.toInt() == row }
                if (i >= 0) {
                    val cells = frame.cells.toMutableList()
                    cells[i] = (cells[i] + 1u) % 3u
                    load(cells)
                }
                performClick()
            }
            return true
        }
        override fun performClick(): Boolean = super.performClick()

        override fun onDraw(c: Canvas) {
            val w = cell
            val right = columns * w
            val bottom = rows * w
            c.translate(leftEdge, topEdge)
            p.style = Paint.Style.FILL
            p.color = Color.WHITE
            c.drawRect(0f, 0f, right, bottom, p)
            val goal = run.path.last()
            val gx = x(goal)
            val gy = y(goal)
            p.color = goalTint
            c.drawRect(gx - w/2, gy - w/2, gx + w/2, gy + w/2, p)
            val defect = run.defect
            if (end && defect != null && defect != goal) {
                val cx = x(defect)
                val cy = y(defect)
                p.color = Color.rgb(255, 240, 243)
                c.drawRect(cx - w/2, cy - w/2, cx + w/2, cy + w/2, p)
            }
            p.color = line
            p.strokeWidth = 0.8f * density
            for (i in 1 until columns) c.drawLine(w*i, 0f, w*i, bottom, p)
            for (i in 1 until rows) c.drawLine(0f, w*i, right, w*i, p)
            p.style = Paint.Style.STROKE
            p.color = Color.rgb(173, 170, 197)
            p.strokeWidth = density
            c.drawRect(0f, 0f, right, bottom, p)
            p.color = Color.rgb(179, 165, 245)
            p.strokeWidth = 1.7f * density
            p.strokeCap = Paint.Cap.ROUND
            p.pathEffect = dashed
            c.drawPath(trail, p)
            p.pathEffect = null
            p.strokeCap = Paint.Cap.BUTT
            p.style = Paint.Style.FILL
            p.color = muted
            p.textSize = 12 * density
            p.typeface = Typeface.MONOSPACE
            p.textAlign = Paint.Align.CENTER
            for (i in 1..columns) c.drawText("$i", (i - 0.5f)*w, bottom + 19*density, p)
            for (i in 1..rows) c.drawText("$i", -14*density, (rows + 0.5f - i)*w + 4*density, p)
            // Karel and the number share the center. Only the arrow rotates.
            val symbol = min(w, 76 * density)
            c.save()
            c.translate(x(frame.position), y(frame.position))
            c.rotate(when (frame.heading) {
                FfiDirection.NORTH -> -90f
                FfiDirection.SOUTH -> 90f
                FfiDirection.WEST -> 180f
                FfiDirection.EAST -> 0f
            })
            c.glyph("mark", symbol * 0.83f)
            c.restore()
            if (frame.position != goal) c.glyph("goal", symbol * 0.74f, gx, gy)

            p.textSize = symbol * 0.28f
            p.typeface = bold
            val baseline = -(p.ascent() + p.descent()) / 2
            run.path.forEachIndexed { i, a ->
                val count = frame.cells[i]
                if (count == 0u) {
                    return@forEachIndexed
                }
                val bad = end && a == defect
                val cx = x(a)
                val cy = y(a)
                c.glyph(if (bad) "error" else "beeper", symbol * 0.44f, cx, cy)
                p.color = if (bad) red else chipInk
                c.drawText("$count", cx, cy + baseline, p)
            }
        }
    }
}
