<script lang="ts">
  import { onDestroy, onMount } from 'svelte'
  import uPlot from 'uplot'
  import 'uplot/dist/uPlot.min.css'

  export let values: number[] = []
  export let secondaryValues: number[] = []
  export let color = '#68d8bd'
  export let secondaryColor = '#8fb8ff'
  export let fill = 'rgba(104, 216, 189, 0.12)'
  export let height = 84
  export let max: number | undefined = undefined
  export let label = 'value'
  export let secondaryLabel = 'secondary'
  export let showSecondary = false

  let host: HTMLDivElement
  let plot: uPlot | undefined
  let observer: ResizeObserver | undefined

  $: if (plot) {
    update(values, secondaryValues)
  }

  onMount(() => {
    build()
    observer = new ResizeObserver(() => resize())
    observer.observe(host)
  })

  onDestroy(() => {
    observer?.disconnect()
    plot?.destroy()
  })

  function build() {
    const width = Math.max(160, host.clientWidth)
    plot = new uPlot(
      {
        width,
        height,
        padding: [4, 0, 2, 0],
        legend: { show: false },
        cursor: { show: false },
        axes: [{ show: false }, { show: false }],
        scales: {
          x: { time: false },
          y: { range: (_self, _min, dataMax) => [0, max ?? Math.max(10, dataMax * 1.1)] },
        },
        series: [
          {},
          {
            label,
            stroke: color,
            fill,
            width: 2,
            points: { show: false },
          },
          {
            label: secondaryLabel,
            stroke: secondaryColor,
            width: showSecondary ? 2 : 0,
            points: { show: false },
          },
        ],
      },
      chartData(values, secondaryValues),
      host,
    )
  }

  function resize() {
    if (!plot) return
    plot.setSize({
      width: Math.max(160, host.clientWidth),
      height,
    })
  }

  function update(primary: number[], secondary: number[]) {
    if (!plot) return
    plot.setData(chartData(primary, secondary))
  }

  function chartData(input: number[], secondary: number[]): uPlot.AlignedData {
    const length = Math.max(input.length, secondary.length, 1)
    const safeValues = padSeries(input, length)
    const safeSecondary = padSeries(secondary, length)
    return [
      Array.from({ length }, (_, index) => index),
      safeValues,
      safeSecondary,
    ]
  }

  function padSeries(input: number[], length: number): number[] {
    const offset = Math.max(0, length - input.length)
    return Array.from({ length }, (_, index) => {
      const value = input[index - offset] ?? 0
      return Number.isFinite(value) ? value : 0
    })
  }
</script>

<div bind:this={host} class="sparkline" aria-label={label}></div>
