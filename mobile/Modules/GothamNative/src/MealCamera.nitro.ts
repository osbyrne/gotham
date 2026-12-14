import { Android, iOS, type HybridObject } from 'nitro-core'

export * from '#nitro/MealCamera'

@iOS({ language: 'swift', implementation: { className: 'HybridMealCamera' } })
@Android({ language: 'kotlin', implementation: { className: 'HybridMealCamera' } })
export declare class MealCamera extends HybridObject {
  static captureMealPhoto(): Promise<string>
  static pickMealPhoto(): Promise<string>
  static readPhotoBase64(filePath: string): Promise<string>
  static readPhotoBytes(filePath: string): Promise<ArrayBuffer>
  static deleteLocalPhoto(filePath: string): void
}
